//! Update check and download (the install step is per platform).
//!
//! A minute after start and then once a day the latest release's next-<platform>.json is read (signature checked
//! first, feed.rs) and the entry this version should take is picked. With automatic update on (the default), a
//! version found by the daily check is installed without asking; otherwise, or from the menu's check, nothing is
//! downloaded until the user picks the update. Then the package is downloaded, checked against that entry (feed.rs) and installed by the
//! platform: Windows runs the new exe, which installs itself as the first install did; macOS also checks the
//! app's code signature and swaps the bundle (platform::install_update).
//! Requests carry only "User-Agent: TalkNap/<version>".
//!
//! The file may also carry the bottom banner's ad placement ids, signed on their own; verified ones are kept in
//! the BannerUnits setting (banner::is_bottom_banner).
//!
//! Settings: UpdateCheck ("0" turns automatic update off: no daily check), SkippedVersion, NotifiedVersion, FailedVersion (the version whose failed
//! automatic install was told), LastVersion, UpdatedFrom
//! (the version the "업데이트 완료" notice still waiting to be shown names), BannerUnits.

use crate::feed::{self, Next, Release, Version, VerifyError};
use crate::{platform, VERSION};
use std::fmt;
use std::io::Read;
use std::path::Path;

pub const MAX_FEED: u64 = 64 * 1024;
pub const MAX_PACKAGE: u64 = 50 * 1024 * 1024;

#[derive(Debug)]
pub enum InstallError {
    Network(String),
    Verify(VerifyError),
    NotInApplications,
    Io(String),
}

impl fmt::Display for InstallError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            InstallError::Network(e) => f.write_str(&text!(update_error.not_downloaded, why = e)),
            InstallError::Verify(e) => write!(f, "{e}"),
            InstallError::NotInApplications => f.write_str(text!(update_error.not_in_applications)),
            InstallError::Io(e) => write!(f, "{e}"),
        }
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(60)))
        .user_agent(format!("TalkNap/{VERSION}"))
        .build()
        .into()
}

fn get_limited(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let mut resp = agent().get(url).call().map_err(|e| e.to_string())?;
    let mut data = Vec::new();
    resp.body_mut().as_reader().take(limit + 1).read_to_end(&mut data).map_err(|e| e.to_string())?;
    if data.len() as u64 > limit { return Err(text!(update_error.feed_too_large).into()); }
    Ok(data)
}

pub enum Check { UpToDate, Available(Release) }

/// Why the check failed: the update information couldn't be fetched, or what came isn't valid (already worded
/// for the user).
#[derive(Debug)]
pub enum CheckError { Network(String), Feed(String) }

impl CheckError {
    pub fn problem(&self) -> crate::notices::Problem {
        match self {
            CheckError::Network(e) => crate::notices::check_failed_offline(e),
            CheckError::Feed(e) => crate::notices::check_failed(e),
        }
    }
}

pub fn check() -> Result<Check, CheckError> {
    let data = get_limited(&feed::next_url(platform::NAME), MAX_FEED).map_err(CheckError::Network)?;
    let next = Next::parse_verified(&data, platform::NAME, crate::keys::PUBLIC_KEYS).map_err(|e| CheckError::Feed(e.to_string()))?;
    if let Some(units) = next.verified_units(crate::keys::PUBLIC_KEYS) {
        platform::set(crate::banner::FEED_UNITS, Some(&units.join(",")));
    }
    Ok(match next.pick(VERSION) { Some(r) => Check::Available(r.clone()), None => Check::UpToDate })
}

/// Downloads the release's package to `dest` (size-limited, link checked first).
pub fn download(r: &Release, dest: &Path) -> Result<(), InstallError> {
    r.check_url().map_err(InstallError::Verify)?;
    let data = get_limited(&r.url, MAX_PACKAGE).map_err(InstallError::Network)?;
    std::fs::write(dest, data).map_err(|e| InstallError::Io(e.to_string()))
}

pub fn enabled() -> bool { platform::get("UpdateCheck").as_deref() != Some("0") }
pub fn set_enabled(on: bool) { platform::set("UpdateCheck", if on { None } else { Some("0") }) }
pub fn skipped() -> Option<String> { platform::get("SkippedVersion") }
pub fn skip(v: &str) { platform::set("SkippedVersion", Some(v)) }
pub fn notified() -> Option<String> { platform::get("NotifiedVersion") }
pub fn set_notified(v: &str) { platform::set("NotifiedVersion", Some(v)) }
pub fn failure_notified() -> Option<String> { platform::get("FailedVersion") }
pub fn set_failure_notified(v: &str) { platform::set("FailedVersion", Some(v)) }

/// The version this copy replaced, if it was just updated to a newer one (not on a first install or a downgrade).
pub fn note_version() -> Option<String> {
    let last = platform::get("LastVersion");
    if last.as_deref() != Some(VERSION) { platform::set("LastVersion", Some(VERSION)); }
    last.filter(|l| upgraded_from(l))
}

/// Keeps the version the "업데이트 완료" notice names (`previous`: note_version's) until the notice is shown: a chain
/// of updates through `via` versions is told once, from the first version (#80).
pub fn hold_updated_from(previous: Option<String>) -> Option<String> {
    let held = platform::get("UpdatedFrom");
    let from = first_version(held.clone(), previous);
    if from != held { platform::set("UpdatedFrom", from.as_deref()); }
    from
}

/// The held version wins over the newer previous one, unless it isn't older than this copy (a downgrade since).
fn first_version(held: Option<String>, previous: Option<String>) -> Option<String> {
    held.filter(|h| upgraded_from(h)).or(previous)
}

/// The held version, forgotten: its notice is being shown.
pub fn take_updated_from() -> Option<String> {
    let held = platform::get("UpdatedFrom");
    if held.is_some() { platform::set("UpdatedFrom", None); }
    held
}

/// Whether the notice waits at start for an update check: only right after an update, with automatic update on. A
/// notice left over from a run that ended before its check is shown right away.
pub fn holds_notice_at_start(just_updated: bool, automatic: bool) -> bool { just_updated && automatic }

/// Whether a check's result is installed without asking: a newer version (not up to date, not a failed check), found
/// by the automatic check (not the menu's), not skipped, and this copy can replace itself. Then a held notice waits
/// for the new copy; otherwise it is shown now.
pub fn installs_unasked(found_newer: bool, interactive: bool, skipped: bool, in_place: bool) -> bool {
    found_newer && !interactive && !skipped && in_place
}

/// Whether a found version is told now: the menu's check always answers; otherwise once per version, and a failed
/// automatic install once per version of its own, so an earlier "새 버전" doesn't keep it quiet.
pub fn tells(interactive: bool, install_failed: bool, version: &str, notified: Option<&str>, failed: Option<&str>) -> bool {
    interactive || (if install_failed { failed } else { notified }) != Some(version)
}

fn upgraded_from(last: &str) -> bool {
    matches!((Version::parse(last), Version::parse(VERSION)), (Some(a), Some(b)) if a < b)
}

/// TalkNap --verify-feed <next-*.json> <package> : for the release workflow. The app being released checks its
/// own next file and package: the default (last) entry must be this very version, so the file points at the
/// release it ships with, and that entry's package must match.
/// Exit codes: 0 ok, 3 not verified, 4 version mismatch, 1 other error.
pub fn verify_command(next_path: &str, package: &str) -> i32 { verify_with(next_path, package, true) }

/// TalkNap --verify-update <next-*.json> <package> : the same checks, made by an installed (older) app on a newer
/// release: the entry this version would take must be this version or newer.
/// Exit codes: 0 ok, 3 not verified, 4 version older (or unreadable), 1 other error.
pub fn verify_update_command(next_path: &str, package: &str) -> i32 { verify_with(next_path, package, false) }

/// The entry to check: when `exact`, the default entry, which must be `mine`; else the one `mine` would take,
/// which must be `mine` or newer (both strictly parsed). `Err` is the exit code.
fn verify_rule<'a>(next: &'a Next, mine: &str, exact: bool) -> Result<&'a Release, i32> {
    if exact {
        let r = next.default_release();
        return if r.version == mine { Ok(r) } else { Err(4) };
    }
    let current = Version::parse(mine).ok_or(4)?;
    let r = next.choose(&current);
    match Version::parse(&r.version) { Some(v) if v >= current => Ok(r), _ => Err(4) }
}

fn verify_with(next_path: &str, package: &str, exact: bool) -> i32 {
    let Ok(data) = std::fs::read(next_path) else { return 1 };
    let next = match Next::parse_verified(&data, platform::NAME, crate::keys::PUBLIC_KEYS) {
        Ok(n) => n,
        Err(VerifyError::BadFeed) => { eprintln!("not readable: bad feed format or wrong platform"); return 1 }
        Err(e) => { eprintln!("not verified: {e}"); return 3; }
    };
    let r = match verify_rule(&next, VERSION, exact) { Ok(r) => r, Err(code) => return code };
    // a list that's there must verify too (an unsigned or mis-signed one would just be ignored by the app)
    if next.has_units() && next.verified_units(crate::keys::PUBLIC_KEYS).is_none() {
        eprintln!("not verified: ad placement ids (units)");
        return 3;
    }
    match platform::verify_package(r, Path::new(package)) {
        Ok(()) => 0,
        Err(e) => { eprintln!("not verified: {e}"); 3 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upgrade_notice_only_after_an_upgrade() {
        assert!(upgraded_from("0.0.1"));
        assert!(!upgraded_from(VERSION));
        assert!(!upgraded_from("999.0.0"));   // downgrade
        assert!(!upgraded_from("not a version"));
    }

    #[test]
    fn notice_names_the_first_version_of_a_chain() {
        let v = |s: &str| Some(s.to_string());
        assert_eq!(first_version(v("0.0.1"), v("0.0.2")), v("0.0.1"));
        assert_eq!(first_version(None, v("0.0.2")), v("0.0.2"));
        assert_eq!(first_version(v("0.0.1"), None), v("0.0.1"));   // quit before the check's result
        assert_eq!(first_version(None, None), None);
        assert_eq!(first_version(v("999.0.0"), None), None);      // downgraded since
        assert_eq!(first_version(v(VERSION), None), None);
    }

    #[test]
    fn notice_waits_only_right_after_an_update_with_automatic_update() {
        assert!(holds_notice_at_start(true, true));
        assert!(!holds_notice_at_start(true, false));
        assert!(!holds_notice_at_start(false, true));
    }

    #[test]
    fn notice_passes_to_the_next_copy_only_when_it_is_installed_unasked() {
        assert!(installs_unasked(true, false, false, true));
        assert!(!installs_unasked(false, false, false, true));  // up to date, or the check failed
        assert!(!installs_unasked(true, true, false, true));    // the menu's check asks first
        assert!(!installs_unasked(true, false, true, true));    // skipped version
        assert!(!installs_unasked(true, false, false, false));  // can't replace itself
    }

    #[test]
    fn a_failed_install_is_told_once_even_after_the_version_was_announced() {
        let v = Some("9.9.9");
        assert!(tells(false, true, "9.9.9", v, None));             // announced before, failing for the first time
        assert!(tells(false, true, "9.9.9", v, Some("9.9.8")));    // an older version's failure was told
        assert!(!tells(false, true, "9.9.9", v, v));               // the next day, failing again
        assert!(tells(false, false, "9.9.9", None, None));
        assert!(!tells(false, false, "9.9.9", v, None));
        assert!(tells(true, false, "9.9.9", v, v));                // the menu's check always answers
    }

    fn rel(below: Option<&str>, version: &str) -> Release {
        Release { below: below.map(String::from), version: version.into(), url: String::new(), size: 1, sha256: String::new() }
    }

    #[test]
    fn verify_feed_needs_this_version() {
        let n = Next::for_test("windows", vec![rel(Some("2.7.0"), "2.7.0"), rel(None, "2.6.0")]);
        assert_eq!(verify_rule(&n, "2.6.0", true).map(|r| r.version.as_str()), Ok("2.6.0"));
        assert_eq!(verify_rule(&n, "2.6.1", true).err(), Some(4));   // default is not this version
        assert_eq!(verify_rule(&n, "2.5.0", true).err(), Some(4));
    }

    #[test]
    fn verify_update_uses_the_via_entry() {
        let n = Next::for_test("windows", vec![rel(Some("3.2.0"), "3.2.0"), rel(None, "3.5.0")]);
        assert_eq!(verify_rule(&n, "2.7.1", false).map(|r| r.version.as_str()), Ok("3.2.0"));
        assert_eq!(verify_rule(&n, "3.2.0", false).map(|r| r.version.as_str()), Ok("3.5.0"));
        assert_eq!(verify_rule(&n, "3.5.0", false).map(|r| r.version.as_str()), Ok("3.5.0"));
        assert_eq!(verify_rule(&n, "4.0.0", false).err(), Some(4));   // the entry is older than this app
        assert_eq!(verify_rule(&n, "x", false).err(), Some(4));
    }
}
