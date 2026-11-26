//! The update feed (feed-windows.json / feed-macos.json, from 2.6.0) and its verification.
//!
//! Copies before 2.6.0 read update-<platform>.json (2.5.2) or latest-<platform>.json (before 2.5.2) instead. Those
//! files stay pinned to the bridge releases (packaging/bridge/), so those copies first update to the bridge and
//! then follow this feed.
//!
//! See docs/update-feed.md:
//!   - the download link must point into this repository's releases,
//!   - size and SHA-256 must match the feed,
//!   - the feed's Ed25519 signature (`signature_ed25519`) over "TalkNap\n<version>\n<sha256 hex>" (UTF-8)
//!     must verify with one of the public keys in keys.rs.
//!

use base64::Engine;
use serde::Deserialize;
use std::cmp::Ordering;
use std::fmt;
use std::io::Read;
use std::path::Path;

pub const REPO: &str = "pandemoniummm/TalkNap";
/// Where release feeds point their downloads (tools/feed-sign): the repository under its name TalkNap.
pub const ASSET_PREFIX: &str = "https://github.com/pandemoniummm/TalkNap/releases/download/";
/// The repository's old name. The bridge feeds (update-*.json, latest-*.json) keep pointing here because the copies
/// before 2.6.0 accept only this prefix (GitHub redirects it), and this copy still accepts it.
pub const OLD_ASSET_PREFIX: &str = "https://github.com/pandemoniummm/KakaoAdHide/releases/download/";
/// Download prefixes this copy accepts: the repository under its new name and under its old name.
pub const ASSET_PREFIXES: &[&str] = &[ASSET_PREFIX, OLD_ASSET_PREFIX];
pub const RELEASES_PAGE: &str = "https://github.com/pandemoniummm/TalkNap/releases/latest";

pub fn feed_url(platform: &str) -> String {
    format!("https://github.com/{REPO}/releases/latest/download/feed-{platform}.json")
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Feed {
    pub version: String,
    pub url: String,
    #[serde(default)]
    pub size: u64,
    pub sha256: String,
    /// Ed25519 over `signed_message`, base64.
    #[serde(default)]
    pub signature_ed25519: String,
    #[serde(default)]
    pub page: Option<String>,
    /// The bottom banner's ad placement ids, signed on their own (`units_message`, Ed25519): KakaoTalk may change
    /// the id without a new release (#10). Copies before 2.5.0 ignore the fields.
    #[serde(default)]
    pub units: Vec<String>,
    #[serde(default)]
    pub units_signature: Option<String>,
}

#[derive(Debug, PartialEq)]
pub enum VerifyError {
    BadFeed,
    OutsideRepository,
    TooLarge,
    SizeMismatch,
    HashMismatch,
    BadSignature,
    NoKeys,
    BadPackage(String),
}

impl fmt::Display for VerifyError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            VerifyError::BadFeed => write!(f, "업데이트 정보 형식이 올바르지 않습니다."),
            VerifyError::OutsideRepository => write!(f, "다운로드 주소가 이 저장소의 릴리스가 아닙니다."),
            VerifyError::TooLarge => write!(f, "파일이 너무 큽니다."),
            VerifyError::SizeMismatch => write!(f, "파일 크기가 맞지 않습니다."),
            VerifyError::HashMismatch => write!(f, "SHA-256이 맞지 않습니다."),
            VerifyError::BadSignature => write!(f, "서명이 맞지 않습니다."),
            VerifyError::NoKeys => write!(f, "공개키가 없습니다."),
            VerifyError::BadPackage(why) => write!(f, "설치 파일을 확인하지 못했습니다: {why}"),
        }
    }
}

impl Feed {
    pub fn parse(data: &[u8]) -> Result<Feed, VerifyError> {
        let data = data.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(data);   // UTF-8 BOM (PowerShell may write one)
        let f: Feed = serde_json::from_slice(data).map_err(|_| VerifyError::BadFeed)?;
        if Version::parse(&f.version).is_none() || f.url.is_empty() || f.sha256.is_empty() || f.signature_ed25519.is_empty() {
            return Err(VerifyError::BadFeed);
        }
        Ok(f)
    }

    pub fn page_url(&self) -> String { self.page.clone().unwrap_or_else(|| RELEASES_PAGE.to_string()) }

    pub fn check_url(&self) -> Result<(), VerifyError> {
        check_asset_url(&self.url)
    }
}

/// x.y.z (two to four parts), compared numerically.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version(Vec<u64>);

impl Version {
    pub fn parse(s: &str) -> Option<Version> {
        let parts: Option<Vec<u64>> = s.split('.').map(|p| p.parse().ok()).collect();
        let mut p = parts?;
        if !(2..=4).contains(&p.len()) { return None; }
        p.resize(4, 0);
        Some(Version(p))
    }
}
impl PartialOrd for Version { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }
impl Ord for Version { fn cmp(&self, o: &Self) -> Ordering { self.0.cmp(&o.0) } }

pub fn signed_message(version: &str, sha256_hex: &str) -> Vec<u8> {
    format!("TalkNap\n{version}\n{}", sha256_hex.to_ascii_lowercase()).into_bytes()
}

/// What `units_signature` signs: "TalkNap-units\n<platform>\n<id>\n<id>…" (UTF-8). The platform is in it so
/// one platform's list can't be passed off as the other's.
pub fn units_message(platform: &str, units: &[String]) -> Vec<u8> {
    let mut m = format!("TalkNap-units\n{platform}");
    for u in units { m.push('\n'); m.push_str(u); }
    m.into_bytes()
}

/// An ad placement id as KakaoTalk sends it: "DAN-" and letters or digits.
pub fn unit_ok(u: &str) -> bool {
    u.len() <= 64 && u.strip_prefix("DAN-").is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// The feed's placement ids for `platform` when they're well formed and their signature verifies with one of
/// `keys`; none otherwise.
pub fn verified_units(feed: &Feed, platform: &str, keys: &[&str]) -> Option<Vec<String>> {
    units_ok(&feed.units, feed.units_signature.as_deref()?, platform, keys)
}

/// Well formed (1 to 20 ids) and signed for `platform` by one of `keys`.
fn units_ok(units: &[String], sig: &str, platform: &str, keys: &[&str]) -> Option<Vec<String>> {
    if units.is_empty() || units.len() > 20 || !units.iter().all(|u| unit_ok(u)) { return None; }
    units_signature_valid(platform, units, sig, keys).then(|| units.to_vec())
}

pub fn units_signature_valid(platform: &str, units: &[String], signature: &str, keys: &[&str]) -> bool {
    ed25519_valid(&units_message(platform, units), signature, keys)
}

/// True when `signature` (base64) over the version and hash verifies with any of `keys`.
pub fn signature_valid(version: &str, sha256_hex: &str, signature: &str, keys: &[&str]) -> bool {
    ed25519_valid(&signed_message(version, sha256_hex), signature, keys)
}

/// Ed25519 `signature` (base64) over `msg`, with any of `keys` (base64, 32 bytes).
pub fn ed25519_valid(msg: &[u8], signature: &str, keys: &[&str]) -> bool {
    let Ok(sig) = base64::engine::general_purpose::STANDARD.decode(signature.trim()) else { return false };
    keys.iter()
        .filter_map(|k| base64::engine::general_purpose::STANDARD.decode(k).ok().filter(|k| k.len() == 32))
        .any(|k| ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, k).verify(msg, &sig).is_ok())
}

pub fn sha256_hex_reader(mut r: impl Read) -> std::io::Result<(String, u64)> {
    let mut ctx = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buf = vec![0u8; 1 << 16];
    let mut size = 0u64;
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 { break; }
        ctx.update(&buf[..n]);
        size += n as u64;
    }
    let hex = ctx.finish().as_ref().iter().map(|b| format!("{b:02x}")).collect();
    Ok((hex, size))
}

/// Checks that the file is exactly what the signed feed describes.
pub fn verify_file(feed: &Feed, path: &Path, keys: &[&str]) -> Result<(), VerifyError> {
    if keys.is_empty() { return Err(VerifyError::NoKeys); }
    let f = std::fs::File::open(path).map_err(|e| VerifyError::BadPackage(e.to_string()))?;
    let (hex, size) = sha256_hex_reader(f).map_err(|e| VerifyError::BadPackage(e.to_string()))?;
    if feed.size != 0 && feed.size != size { return Err(VerifyError::SizeMismatch); }
    if hex != feed.sha256.to_ascii_lowercase() { return Err(VerifyError::HashMismatch); }
    if !signature_valid(&feed.version, &hex, &feed.signature_ed25519, keys) { return Err(VerifyError::BadSignature); }
    Ok(())
}

/// The via feed (next-windows.json / next-macos.json): a short list of releases, each a signed step an old copy
/// can take on its way to the newest one. See `Next::choose`.
pub fn next_url(platform: &str) -> String {
    format!("https://github.com/{REPO}/releases/latest/download/next-{platform}.json")
}

/// The most entries a `next-*.json` may have.
pub const MAX_RELEASES: usize = 16;

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Release {
    /// Copies older than this take this entry. Only the last (default) entry has none.
    #[serde(default)]
    pub below: Option<String>,
    pub version: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

impl Release {
    pub fn check_url(&self) -> Result<(), VerifyError> { check_asset_url(&self.url) }

    /// The page to open when updating in place fails.
    pub fn page_url(&self) -> String { format!("https://github.com/{REPO}/releases/tag/v{}", self.version) }
}

/// Download links must point into this repository's releases, with no `..`.
fn check_asset_url(url: &str) -> Result<(), VerifyError> {
    let inside = ASSET_PREFIXES.iter().any(|p| url.starts_with(p) && !url[p.len()..].contains(".."));
    if inside { Ok(()) } else { Err(VerifyError::OutsideRepository) }
}

/// The file as parsed, before any check. Private so a `Next` (whose lists callers may trust) can only come from
/// `Next::parse_verified`.
#[derive(Deserialize)]
struct RawNext {
    platform: String,
    releases: Vec<Release>,
    signature: String,
    #[serde(default)]
    units: Vec<String>,
    #[serde(default)]
    units_signature: Option<String>,
}

/// A `next-*.json` that passed `Next::parse_verified`: well formed, for this platform, correctly signed.
#[derive(Debug, Clone, PartialEq)]
pub struct Next {
    platform: String,
    releases: Vec<Release>,
    /// Same as `Feed::units`: signed on their own with `units_message`.
    units: Vec<String>,
    units_signature: Option<String>,
}

/// What `Next::signature` signs: "TalkNap-next\n<platform>" and then, for each entry in file order,
/// "\n<below or ->\t<version>\t<size>\t<sha256 lowercase>\t<url>" (UTF-8). Every field that picks, orders or
/// fetches a release is in it, so none can be changed, dropped or reordered without breaking the signature.
pub fn next_message(platform: &str, releases: &[Release]) -> Vec<u8> {
    let mut m = format!("TalkNap-next\n{platform}");
    for r in releases {
        m.push_str(&format!("\n{}\t{}\t{}\t{}\t{}", r.below.as_deref().unwrap_or("-"), r.version, r.size, r.sha256.to_ascii_lowercase(), r.url));
    }
    m.into_bytes()
}

impl Next {
    /// BOM → JSON → shape → platform → signature. A malformed file is `BadFeed` before the signature is looked at;
    /// the shape rules also keep a field from smuggling a separator into the signed message.
    pub fn parse_verified(data: &[u8], platform: &str, keys: &[&str]) -> Result<Next, VerifyError> {
        let data = data.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(data);   // UTF-8 BOM (PowerShell may write one)
        let raw: RawNext = serde_json::from_slice(data).map_err(|_| VerifyError::BadFeed)?;
        check_shape(&raw.releases)?;
        if raw.platform != platform { return Err(VerifyError::BadFeed); }
        if !ed25519_valid(&next_message(&raw.platform, &raw.releases), &raw.signature, keys) { return Err(VerifyError::BadSignature); }
        Ok(Next { platform: raw.platform, releases: raw.releases, units: raw.units, units_signature: raw.units_signature })
    }

    pub fn platform(&self) -> &str { &self.platform }

    pub fn releases(&self) -> &[Release] { &self.releases }

    /// The release a copy at `current` should take: from the top, the first entry whose `below` is above `current`;
    /// otherwise the default (last) entry.
    pub fn choose(&self, current: &Version) -> &Release {
        self.releases.iter()
            .find(|r| r.below.as_deref().and_then(Version::parse).is_some_and(|b| *current < b))
            .unwrap_or_else(|| self.default_release())
    }

    /// The chosen release when it is newer than `current`; none when up to date or `current` isn't a version.
    pub fn pick(&self, current: &str) -> Option<&Release> {
        let current = Version::parse(current)?;
        let r = self.choose(&current);
        (Version::parse(&r.version)? > current).then_some(r)
    }

    pub fn default_release(&self) -> &Release { self.releases.last().expect("checked by parse_verified") }

    pub fn verified_units(&self, keys: &[&str]) -> Option<Vec<String>> {
        units_ok(&self.units, self.units_signature.as_deref()?, &self.platform, keys)
    }
}

/// 1 to 16 entries: every one but the last has `below`, the last (default) has none; each is well formed.
fn check_shape(releases: &[Release]) -> Result<(), VerifyError> {
    let Some((default, via)) = releases.split_last() else { return Err(VerifyError::BadFeed) };
    if releases.len() > MAX_RELEASES || default.below.is_some() || via.iter().any(|r| r.below.is_none()) {
        return Err(VerifyError::BadFeed);
    }
    let plain = |s: &str| !s.contains(['\t', '\n', '\r']);
    let ok = releases.iter().all(|r| {
        r.size > 0
            && r.sha256.len() == 64 && r.sha256.bytes().all(|b| b.is_ascii_hexdigit())
            && Version::parse(&r.version).is_some()
            && r.below.as_deref().is_none_or(|b| Version::parse(b).is_some())
            && plain(&r.version) && plain(&r.url) && plain(&r.sha256) && r.below.as_deref().is_none_or(plain)
    });
    if ok { Ok(()) } else { Err(VerifyError::BadFeed) }
}

/// Checks size and SHA-256 only: the signature over them was verified in `Next::parse_verified`.
pub fn verify_release_file(r: &Release, path: &Path) -> Result<(), VerifyError> {
    let f = std::fs::File::open(path).map_err(|e| VerifyError::BadPackage(e.to_string()))?;
    let (hex, size) = sha256_hex_reader(f).map_err(|e| VerifyError::BadPackage(e.to_string()))?;
    if r.size != size { return Err(VerifyError::SizeMismatch); }
    if hex != r.sha256.to_ascii_lowercase() { return Err(VerifyError::HashMismatch); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::PUBLIC_KEYS;
    use base64::engine::general_purpose::STANDARD as B64;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    // A throwaway test key (not a release key).
    fn test_key() -> (Ed25519KeyPair, String) {
        let k = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let public = B64.encode(k.public_key().as_ref());
        (k, public)
    }

    const SHA: &str = "3f1c0e6a9b4d2c7e8f0a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60";

    fn signed_feed() -> (Feed, String) {
        let (k, public) = test_key();
        let sig = B64.encode(k.sign(&signed_message("2.5.1", SHA)).as_ref());
        let json = format!(r#"{{"version":"2.5.1","url":"{ASSET_PREFIX}v2.5.1/TalkNap.exe","size":1,"sha256":"{SHA}","signature":"rsa","signature_ed25519":"{sig}"}}"#);
        (Feed::parse(json.as_bytes()).unwrap(), public)
    }

    #[test]
    fn signature_verifies() {
        let (f, public) = signed_feed();
        let keys = [public.as_str()];
        assert!(signature_valid(&f.version, &f.sha256, &f.signature_ed25519, &keys));
        assert!(signature_valid(&f.version, &f.sha256.to_uppercase(), &f.signature_ed25519, &keys));
        assert!(f.check_url().is_ok());
    }

    #[test]
    fn tampering_fails() {
        let (f, public) = signed_feed();
        let keys = [public.as_str()];
        assert!(!signature_valid("2.5.2", &f.sha256, &f.signature_ed25519, &keys));
        let mut sha: Vec<char> = f.sha256.chars().collect();
        sha[0] = if sha[0] == '0' { '1' } else { '0' };
        assert!(!signature_valid(&f.version, &sha.iter().collect::<String>(), &f.signature_ed25519, &keys));
        assert!(!signature_valid(&f.version, &f.sha256, "not base64!", &keys));
        assert!(!signature_valid(&f.version, &f.sha256, &f.signature_ed25519, &[]));
        assert!(!signature_valid(&f.version, &f.sha256, &f.signature_ed25519, PUBLIC_KEYS));   // another key
    }

    #[test]
    fn urls() {
        let (mut f, _) = signed_feed();
        f.url = "https://github.com/someone/TalkNap/releases/download/v1/x.exe".into();
        assert_eq!(f.check_url(), Err(VerifyError::OutsideRepository));
        f.url = format!("{ASSET_PREFIX}../../evil");
        assert_eq!(f.check_url(), Err(VerifyError::OutsideRepository));
        // the repository under its new name (TalkNap) is accepted too
        f.url = "https://github.com/pandemoniummm/TalkNap/releases/download/v2.6.0/KakaoAdHide-windows.exe".into();
        assert_eq!(f.check_url(), Ok(()));
        f.url = format!("{OLD_ASSET_PREFIX}v2.6.0/KakaoAdHide-windows.exe");
        assert_eq!(f.check_url(), Ok(()));
        f.url = format!("{ASSET_PREFIX}v2.7.0/TalkNap.exe");
        assert_eq!(f.check_url(), Ok(()));
        assert_eq!(ASSET_PREFIX, "https://github.com/pandemoniummm/TalkNap/releases/download/");
        assert_eq!(ASSET_PREFIXES, [ASSET_PREFIX, OLD_ASSET_PREFIX]);
        f.url = "https://github.com/pandemoniummm/TalkNap/releases/download/../../evil".into();
        assert_eq!(f.check_url(), Err(VerifyError::OutsideRepository));
        f.url = "https://github.com/pandemoniummm/TalkNapX/releases/download/v1/x.exe".into();
        assert_eq!(f.check_url(), Err(VerifyError::OutsideRepository));
        // the 2.6.0+ feed; update-*.json stays pinned for 2.5.2
        assert_eq!(feed_url("macos"), "https://github.com/pandemoniummm/TalkNap/releases/latest/download/feed-macos.json");
    }

    #[test]
    fn messages_use_the_new_name() {
        assert_eq!(signed_message("2.6.0", "AB"), b"TalkNap\n2.6.0\nab".to_vec());
        assert_eq!(units_message("macos", &["DAN-a".into()]), b"TalkNap-units\nmacos\nDAN-a".to_vec());
        assert_eq!(feed_url("windows"), "https://github.com/pandemoniummm/TalkNap/releases/latest/download/feed-windows.json");
    }

    #[test]
    fn old_name_signatures_fail() {
        let (k, public) = test_key();
        let keys = [public.as_str()];
        let old = B64.encode(k.sign(format!("KakaoAdHide\n2.6.0\n{SHA}").as_bytes()).as_ref());
        assert!(!signature_valid("2.6.0", SHA, &old, &keys));
        let units = vec!["DAN-a".to_string()];
        let old_units = B64.encode(k.sign(b"KakaoAdHide-units\nwindows\nDAN-a").as_ref());
        assert!(!units_signature_valid("windows", &units, &old_units, &keys));
    }

    #[test]
    fn parsing() {
        assert_eq!(Feed::parse(b"{}"), Err(VerifyError::BadFeed));
        let bad = br#"{"version":"x","url":"u","size":1,"sha256":"a","signature_ed25519":"b"}"#;
        assert_eq!(Feed::parse(bad), Err(VerifyError::BadFeed));
        let mut bom = vec![0xEF, 0xBB, 0xBF];
        bom.extend_from_slice(br#"{"version":"1.2.3","url":"u","size":1,"sha256":"a","signature_ed25519":"b"}"#);
        assert_eq!(Feed::parse(&bom).unwrap().version, "1.2.3");
        // a feed without an Ed25519 signature (as before 2.5.1) isn't one this app can check
        assert_eq!(Feed::parse(br#"{"version":"1.0.0","url":"u","size":1,"sha256":"a","signature":"b"}"#), Err(VerifyError::BadFeed));
    }

    #[test]
    fn versions() {
        let v = |s| Version::parse(s).unwrap();
        assert!(v("1.0.10") > v("1.0.9"));
        assert_eq!(v("1.1"), v("1.1.0"));
        assert!(v("2.0.0") > v("1.99.99"));
        assert!(Version::parse("1.0.0-beta").is_none());
    }

    #[test]
    fn units() {
        let (k, public) = test_key();
        let keys = [public.as_str()];
        let (mut f, _) = signed_feed();
        assert!(f.units.is_empty() && verified_units(&f, "windows", &keys).is_none());   // none in the feed
        f.units = vec!["DAN-test1".into(), "DAN-test2".into()];
        f.units_signature = Some(B64.encode(k.sign(&units_message("windows", &f.units)).as_ref()));
        assert_eq!(verified_units(&f, "windows", &keys), Some(f.units.clone()));
        assert!(verified_units(&f, "macos", &keys).is_none());   // the other platform's list
        assert!(verified_units(&f, "windows", PUBLIC_KEYS).is_none());   // another key
        let mut g = f.clone();
        g.units.push("DAN-test3".into());
        assert!(verified_units(&g, "windows", &keys).is_none());
        g.units = vec!["DAN-test2".into(), "DAN-test1".into()];
        assert!(verified_units(&g, "windows", &keys).is_none());
        assert!(unit_ok("DAN-FTsOAPU4yZ6oHLGy") && !unit_ok("DAN-") && !unit_ok("DAN-a b") && !unit_ok("x-1"));
        // the fields parse, and a feed without them still does
        let j = br#"{"version":"1.2.3","url":"u","sha256":"a","signature_ed25519":"b","units":["DAN-x"],"units_signature":"c"}"#;
        assert_eq!(Feed::parse(j).unwrap().units, vec!["DAN-x".to_string()]);
    }

    #[test]
    fn release_keys() {
        // a primary and a backup key, both Ed25519 public keys
        assert_eq!(PUBLIC_KEYS.len(), 2);
        assert_ne!(PUBLIC_KEYS[0], PUBLIC_KEYS[1]);
        assert!(PUBLIC_KEYS.iter().all(|k| B64.decode(k).map(|k| k.len() == 32).unwrap_or(false)));
    }

    // ---- next-*.json ----

    fn rel(below: Option<&str>, version: &str) -> Release {
        Release { below: below.map(String::from), version: version.into(), url: format!("{ASSET_PREFIX}v{version}/TalkNap.exe"), size: 1, sha256: SHA.into() }
    }
    fn release_json(r: &Release) -> serde_json::Value {
        let mut o = serde_json::json!({"version": r.version, "url": r.url, "size": r.size, "sha256": r.sha256});
        if let Some(b) = &r.below { o["below"] = b.clone().into(); }
        o
    }
    fn next_value(platform: &str, releases: &[Release]) -> serde_json::Value {
        let (k, _) = test_key();
        let sig = B64.encode(k.sign(&next_message(platform, releases)).as_ref());
        serde_json::json!({"platform": platform, "releases": releases.iter().map(release_json).collect::<Vec<_>>(), "signature": sig})
    }
    fn signed_next(platform: &str, releases: &[Release]) -> String { next_value(platform, releases).to_string() }
    fn three() -> Vec<Release> { vec![rel(Some("3.2.0"), "3.2.0"), rel(Some("3.4.0"), "3.4.0"), rel(None, "3.5.0")] }
    fn parse_next(json: &str) -> Result<Next, VerifyError> {
        let (_, public) = test_key();
        Next::parse_verified(json.as_bytes(), "windows", &[public.as_str()])
    }
    fn v(s: &str) -> Version { Version::parse(s).unwrap() }

    #[test]
    fn next_message_format() {
        let r = vec![rel(Some("3.2.0"), "3.2.0"), rel(None, "3.5.0")];
        assert_eq!(next_message("windows", &r), format!(
            "TalkNap-next\nwindows\n3.2.0\t3.2.0\t1\t{SHA}\t{ASSET_PREFIX}v3.2.0/TalkNap.exe\n-\t3.5.0\t1\t{SHA}\t{ASSET_PREFIX}v3.5.0/TalkNap.exe").into_bytes());
    }

    #[test]
    fn choose_follows_the_first_matching_rule() {
        let n = parse_next(&signed_next("windows", &three())).unwrap();
        assert_eq!(n.choose(&v("2.7.1")).version, "3.2.0");
        assert_eq!(n.choose(&v("3.2.0")).version, "3.4.0");   // below is exclusive
        assert_eq!(n.choose(&v("3.4.0")).version, "3.5.0");
        assert_eq!(n.default_release().version, "3.5.0");
        assert_eq!(n.pick("2.7.1").unwrap().version, "3.2.0");
    }

    #[test]
    fn same_version_is_up_to_date() {
        let n = parse_next(&signed_next("windows", &three())).unwrap();
        assert!(n.pick("3.5.0").is_none());
        assert!(n.pick("9.0.0").is_none());
        assert!(n.pick("x").is_none());
        assert_eq!(n.pick("3.4.0").unwrap().version, "3.5.0");
    }

    #[test]
    fn tampering_is_rejected() {
        let (k, public) = test_key();
        let keys = [public.as_str()];
        let base = next_value("windows", &three());
        let check = |f: &dyn Fn(&mut serde_json::Value)| {
            let mut j = base.clone();
            f(&mut j);
            assert_eq!(Next::parse_verified(j.to_string().as_bytes(), "windows", &keys).err(), Some(VerifyError::BadSignature), "{j}");
        };
        check(&|j| { j["releases"].as_array_mut().unwrap().remove(1); });   // drop a via entry
        check(&|j| { j["releases"].as_array_mut().unwrap().swap(0, 1); });   // reorder (shape stays valid)
        check(&|j| j["releases"][0]["below"] = "3.3.0".into());
        check(&|j| j["releases"][2]["url"] = format!("{ASSET_PREFIX}v3.5.0/Other.exe").into());
        check(&|j| j["releases"][2]["size"] = 2.into());
        check(&|j| j["releases"][2]["sha256"] = SHA.replace('3', "4").into());
        check(&|j| j["releases"][2]["version"] = "3.6.0".into());
        // signed for the other platform
        let mac = signed_next("macos", &three());
        assert_eq!(Next::parse_verified(mac.as_bytes(), "windows", &keys).err(), Some(VerifyError::BadFeed));
        let mut j = next_value("macos", &three());
        j["platform"] = "windows".into();
        assert_eq!(Next::parse_verified(j.to_string().as_bytes(), "windows", &keys).err(), Some(VerifyError::BadSignature));
        // old message formats
        let old = B64.encode(k.sign(format!("TalkNap\n3.5.0\n{SHA}").as_bytes()).as_ref());
        let mut j = base.clone();
        j["signature"] = old.into();
        assert_eq!(Next::parse_verified(j.to_string().as_bytes(), "windows", &keys).err(), Some(VerifyError::BadSignature));
        let units = B64.encode(k.sign(&units_message("windows", &["DAN-a".to_string()])).as_ref());
        j["signature"] = units.into();
        assert_eq!(Next::parse_verified(j.to_string().as_bytes(), "windows", &keys).err(), Some(VerifyError::BadSignature));
    }

    #[test]
    fn bad_shapes_are_rejected() {
        let bad = |releases: Vec<Release>| assert_eq!(parse_next(&signed_next("windows", &releases)).err(), Some(VerifyError::BadFeed), "{releases:?}");
        bad(vec![]);
        bad(vec![rel(Some("3.2.0"), "3.2.0")]);   // no default
        bad(vec![rel(None, "3.4.0"), rel(None, "3.5.0")]);   // two defaults
        bad(vec![rel(None, "3.5.0"), rel(Some("3.2.0"), "3.2.0")]);   // default not last
        let mut many: Vec<Release> = (0..16).map(|i| rel(Some("3.2.0"), &format!("3.{i}.0"))).collect();
        many.push(rel(None, "3.5.0"));   // 17
        bad(many.clone());
        many.remove(0);   // 16 is fine
        assert!(parse_next(&signed_next("windows", &many)).is_ok());
        let mut r = rel(None, "3.5.0"); r.size = 0; bad(vec![r]);
        let mut r = rel(None, "3.5.0"); r.sha256 = SHA[1..].into(); bad(vec![r]);
        let mut r = rel(None, "3.5.0"); r.sha256 = SHA.replace('3', "g"); bad(vec![r]);
        bad(vec![rel(None, "1.0.0-beta")]);
        bad(vec![rel(Some("x"), "3.2.0"), rel(None, "3.5.0")]);
        bad(vec![rel(Some("-"), "3.2.0"), rel(None, "3.5.0")]);   // would sign like a missing `below`
        for c in ["\t", "\n", "\r"] {
            let mut r = rel(None, "3.5.0"); r.url = format!("{ASSET_PREFIX}v3.5.0/{c}x.exe"); bad(vec![r]);
            let mut r = rel(None, "3.5.0"); r.version = format!("3.5.0{c}"); bad(vec![r]);
            let mut r = rel(None, "3.5.0"); r.sha256 = format!("{}{c}", &SHA[1..]); bad(vec![r]);
            let mut b = rel(Some("3.2.0"), "3.2.0"); b.below = Some(format!("3.2.0{c}")); bad(vec![b, rel(None, "3.5.0")]);
        }
        // plain JSON failure, and a file for another platform
        assert_eq!(parse_next("{}").err(), Some(VerifyError::BadFeed));
        assert_eq!(parse_next(&signed_next("macos", &three())).err(), Some(VerifyError::BadFeed));
    }

    #[test]
    fn next_accepts_bom_and_crlf() {
        let pretty = serde_json::to_string_pretty(&next_value("windows", &three())).unwrap().replace('\n', "\r\n");
        let mut data = vec![0xEF, 0xBB, 0xBF];
        data.extend_from_slice(pretty.as_bytes());
        let (_, public) = test_key();
        assert!(Next::parse_verified(&data, "windows", &[public.as_str()]).is_ok());
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let mut j = next_value("windows", &three());
        j["extra"] = 1.into();
        j["releases"][0]["arch"] = "x".into();
        assert!(parse_next(&j.to_string()).is_ok());
    }

    #[test]
    fn uppercase_sha_verifies() {
        let path = std::env::temp_dir().join(format!("talknap-feed-upper-{}", std::process::id()));
        std::fs::write(&path, b"x").unwrap();
        let (hex, size) = sha256_hex_reader(&b"x"[..]).unwrap();
        let mut r = rel(None, "3.5.0");
        r.sha256 = hex.to_uppercase();
        r.size = size;
        // the signature is over the lowercase form, so an uppercase file still verifies
        let n = parse_next(&signed_next("windows", &[r])).unwrap();
        assert_eq!(verify_release_file(n.default_release(), &path), Ok(()));
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn backup_key_verifies() {
        let (_, public) = test_key();
        let json = signed_next("windows", &three());
        let other = PUBLIC_KEYS[0];
        assert!(Next::parse_verified(json.as_bytes(), "windows", &[other, public.as_str()]).is_ok());
        assert_eq!(Next::parse_verified(json.as_bytes(), "windows", &[other]).err(), Some(VerifyError::BadSignature));
        assert_eq!(Next::parse_verified(json.as_bytes(), "windows", &[]).err(), Some(VerifyError::BadSignature));
    }

    #[test]
    fn release_file_and_urls() {
        let path = std::env::temp_dir().join(format!("talknap-feed-file-{}", std::process::id()));
        std::fs::write(&path, b"hello").unwrap();
        let (hex, size) = sha256_hex_reader(&b"hello"[..]).unwrap();
        let mut r = rel(None, "3.5.0");
        r.sha256 = hex;
        r.size = size;
        assert_eq!(verify_release_file(&r, &path), Ok(()));
        let mut bad = r.clone();
        bad.size = size + 1;
        assert_eq!(verify_release_file(&bad, &path), Err(VerifyError::SizeMismatch));
        let mut bad = r.clone();
        bad.sha256 = SHA.into();
        assert_eq!(verify_release_file(&bad, &path), Err(VerifyError::HashMismatch));
        std::fs::remove_file(&path).ok();
        assert!(matches!(verify_release_file(&r, &path), Err(VerifyError::BadPackage(_))));

        assert_eq!(r.check_url(), Ok(()));
        r.url = "https://github.com/someone/TalkNap/releases/download/v1/x.exe".into();
        assert_eq!(r.check_url(), Err(VerifyError::OutsideRepository));
        r.url = format!("{ASSET_PREFIX}../../evil");
        assert_eq!(r.check_url(), Err(VerifyError::OutsideRepository));
        assert_eq!(rel(None, "3.5.0").page_url(), "https://github.com/pandemoniummm/TalkNap/releases/tag/v3.5.0");
        assert_eq!(next_url("macos"), "https://github.com/pandemoniummm/TalkNap/releases/latest/download/next-macos.json");
    }

    #[test]
    fn next_units() {
        let (k, public) = test_key();
        let keys = [public.as_str()];
        let mut j = next_value("windows", &three());
        assert!(parse_next(&j.to_string()).unwrap().verified_units(&keys).is_none());   // none in the file
        let units = vec!["DAN-test1".to_string(), "DAN-test2".to_string()];
        j["units"] = serde_json::json!(units);
        j["units_signature"] = B64.encode(k.sign(&units_message("windows", &units)).as_ref()).into();
        let n = parse_next(&j.to_string()).unwrap();
        assert_eq!(n.verified_units(&keys), Some(units.clone()));
        assert!(n.verified_units(PUBLIC_KEYS).is_none());   // another key
        let mut g = n.clone();
        g.units.push("DAN-test3".into());
        assert!(g.verified_units(&keys).is_none());
        let mut g = n.clone();
        g.units = vec![];
        assert!(g.verified_units(&keys).is_none());
        // the other platform's list
        j["units_signature"] = B64.encode(k.sign(&units_message("macos", &units)).as_ref()).into();
        assert!(parse_next(&j.to_string()).unwrap().verified_units(&keys).is_none());
    }
}
