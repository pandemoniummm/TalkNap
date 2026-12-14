//! macOS: TalkNap.app in /Applications (or ~/Applications), a menu bar item, a LaunchAgent to start at login,
//! settings in ~/Library/Application Support/TalkNap/settings.json.
//!
//! Up to 2.6.0 the app was KakaoAdHide.app (bundle id io.github.pandemoniummm.KakaoAdHide, data in
//! ~/Library/Application Support/KakaoAdHide). 2.6.0 updates by swapping it for TalkNap.app; `migrate_old` then
//! moves the rest over at each start. The OLD_* names are kept only to find and remove what the old app left.

use crate::certs::Paths;
use crate::feed::{self, Release, VerifyError};
use crate::{hosts, setup};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const NAME: &str = "macos";
pub const BUNDLE_ID: &str = "io.github.pandemoniummm.TalkNap";
pub const APP_NAME: &str = "TalkNap.app";
pub const UPDATE_ASSET: &str = "TalkNap.dmg";

/// SHA-1 of the self-signed "TalkNap Code Signing" certificate (tools/new-macos-signing-cert.sh --name TalkNap).
/// 2.6.0 accepts TalkNap.app only with this certificate: changing it cuts installed apps off from updates.
pub const SIGNING_CERT_SHA1: &str = "82E7C479987E47FEAA2A457F64A8F09205F0CA77";

/// The app up to 2.6.0: only used to find and remove it, its data and its login item.
pub const OLD_BUNDLE_ID: &str = "io.github.pandemoniummm.KakaoAdHide";
pub const OLD_APP_NAME: &str = "KakaoAdHide.app";
/// The old name as it appears in crash report file names (the old executable was Contents/MacOS/KakaoAdHide).
const OLD_NAME: &str = "KakaoAdHide";

/// What a downloaded update must be signed with, checked on top of the feed signature. Moving to a Developer ID
/// later: first ship a version that also accepts it (... or anchor apple generic and certificate leaf[subject.OU]
/// = "<TEAM>"), and only then sign with it.
fn requirement(id: &str, sha1: &str) -> String {
    format!("identifier \"{id}\" and certificate leaf = H\"{sha1}\"")
}

fn home() -> PathBuf { PathBuf::from(std::env::var_os("HOME").unwrap_or_default()) }

pub fn data_dir() -> PathBuf { home().join("Library/Application Support/TalkNap") }

/// Where KakaoAdHide (2.6.0 and earlier) kept its settings and certificate.
fn old_data_dir() -> PathBuf { home().join("Library/Application Support").join(OLD_NAME) }

// ---------------------------------------------------------------- settings

fn settings_path() -> PathBuf { data_dir().join("settings.json") }

fn load() -> BTreeMap<String, String> {
    std::fs::read(settings_path()).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default()
}

pub fn get(name: &str) -> Option<String> { load().get(name).cloned() }

/// For server.log: "macOS <version> (<arch>)".
pub fn os_version() -> String {
    let v = Command::new("/usr/bin/sw_vers").arg("-productVersion").output().ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    format!("macOS {v} ({})", std::env::consts::ARCH)
}

pub fn set(name: &str, value: Option<&str>) {
    let mut m = load();
    match value { Some(v) => { m.insert(name.into(), v.into()); } None => { m.remove(name); } }
    let _ = std::fs::create_dir_all(data_dir());
    let _ = std::fs::write(settings_path(), serde_json::to_vec_pretty(&m).unwrap_or_default());
}

// ---------------------------------------------------------------- certificate trust

fn login_keychain() -> PathBuf { home().join("Library/Keychains/login.keychain-db") }

pub fn certificate_trusted(p: &Paths) -> bool {
    p.pem.exists()
        && Command::new("/usr/bin/security")
            .args(["verify-cert", "-c"]).arg(&p.pem)
            .args(["-p", "ssl", "-n", hosts::AD_HOSTS[0], "-L", "-q"])
            .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
            .status().map(|s| s.success()).unwrap_or(false)
}

/// Adds the certificate to the login keychain, trusted for SSL only (trustRoot: it is self-signed, so macOS
/// treats it as a root). macOS asks for the user's password.
pub fn trust_certificate(p: &Paths) -> Result<(), String> {
    let ok = Command::new("/usr/bin/security")
        .args(["add-trusted-cert", "-r", "trustRoot", "-p", "ssl", "-k"]).arg(login_keychain()).arg(&p.pem)
        .status().map(|s| s.success()).unwrap_or(false);
    if ok { Ok(()) } else { Err("인증서가 등록되지 않았습니다.\n메뉴에서 '광고 칸 비우기 시작'을 다시 눌러 주세요.".into()) }
}

pub fn untrust_certificate(p: &Paths) {
    let _ = Command::new("/usr/bin/security").arg("remove-trusted-cert").arg(&p.pem).status();
    if let Ok(der) = std::fs::read(&p.der) {
        let _ = Command::new("/usr/bin/security")
            .args(["delete-certificate", "-Z", &setup::sha1_hex(&der)]).arg(login_keychain()).status();
    }
}

/// Deletes a certificate `trust_certificate` failed on from the login keychain. `add-trusted-cert` imports the
/// certificate before macOS asks for the password, so a declined (or failed) ask leaves it there without trust
/// settings; once its files are gone nothing else would find it again. Deleted by its SHA-1 only, without
/// `remove-trusted-cert` or `-t`: those change the user trust settings, which can ask for the password a second
/// time right after the user said no, and there are none to remove. Deleting the item from the (unlocked) login
/// keychain doesn't ask.
pub fn forget_declined_certificate(p: &Paths) {
    if let Ok(der) = std::fs::read(&p.der) {
        let _ = Command::new("/usr/bin/security")
            .args(["delete-certificate", "-Z", &setup::sha1_hex(&der)]).arg(login_keychain())
            .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
    }
}

/// SHA-1 hashes of the login keychain's certificates whose name contains `cn` (`security find-certificate -Z`).
fn certificate_hashes(cn: &str) -> Vec<String> {
    let Ok(out) = Command::new("/usr/bin/security")
        .args(["find-certificate", "-a", "-c", cn, "-Z"]).arg(login_keychain())
        .stderr(std::process::Stdio::null()).output() else { return Vec::new() };
    if !out.status.success() { return Vec::new(); }
    sha1_hashes(&String::from_utf8_lossy(&out.stdout))
}

/// The `SHA-1 hash:` lines of a `security find-certificate -Z` listing.
fn sha1_hashes(listing: &str) -> Vec<String> {
    listing.lines()
        .filter_map(|l| l.trim().strip_prefix("SHA-1 hash:")).map(|h| h.trim().to_string()).filter(|h| !h.is_empty()).collect()
}

fn old_certificate_hashes() -> Vec<String> { certificate_hashes(crate::certs::OLD_COMMON_NAME) }

/// Deletes the certificates with our name that are still in the login keychain after the ones in `certs/` were
/// removed: left when the user declined trusting one before `forget_declined_certificate` existed (2.7.0 test
/// builds), or whose files were lost. The name is ours alone. Without `-t`, so it doesn't ask for the password: such a certificate has no trust
/// settings, and one that did (its files lost) would keep only settings for a certificate that is gone.
pub fn remove_leftover_certificates() {
    for hash in certificate_hashes(crate::certs::COMMON_NAME) {
        let _ = Command::new("/usr/bin/security").args(["delete-certificate", "-Z", &hash]).arg(login_keychain())
            .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
    }
}

/// True when the login keychain holds a certificate whose name is the old CN.
pub fn old_certificates_present() -> bool { !old_certificate_hashes().is_empty() }

/// Deletes every old-CN certificate from the login keychain (-t also drops its user trust settings).
/// Whether it worked is decided by looking again, not by the exit codes. macOS may ask for the password for each
/// one: the first that is still there afterwards (declined) ends it, so the question doesn't come back; the next
/// start asks again.
pub fn remove_old_certificates() -> Result<(), String> {
    for hash in old_certificate_hashes() {
        let _ = Command::new("/usr/bin/security").args(["delete-certificate", "-Z", &hash, "-t"]).arg(login_keychain()).status();
        if old_certificate_hashes().contains(&hash) { break; }
    }
    if old_certificates_present() { Err("옛 인증서를 지우지 못했습니다.".into()) } else { Ok(()) }
}

// ---------------------------------------------------------------- hosts (administrator)

/// Writes the hosts file with or without our entries. macOS asks for an administrator password; only a fixed
/// copy of a file we just wrote is run as root.
pub fn set_hosts(add: bool) -> Result<(), String> {
    let current = hosts::read().map_err(|e| e.to_string())?;
    let new = if add { hosts::add(&current) } else { hosts::remove(&current) };
    let tmp = data_dir().join("hosts.new");
    std::fs::create_dir_all(data_dir()).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, new).map_err(|e| e.to_string())?;
    let prompt = if add { "TalkNap이 카카오톡 광고 주소 두 개를 이 Mac으로 돌리려고 합니다." }
                 else { "TalkNap이 hosts 파일에 넣었던 두 줄을 지우려고 합니다." };
    let script = format!(
        // The resolver didn't always pick up the new file after a plain HUP: flush, then restart it (launchd
        // starts it again at once). The flush steps run even if an earlier one fails.
        "on run argv\n do shell script \"/bin/cp \" & quoted form of (item 1 of argv) & \" /etc/hosts && /usr/sbin/chown root:wheel /etc/hosts && /bin/chmod 644 /etc/hosts; r=$?; /usr/bin/dscacheutil -flushcache; /usr/bin/killall -HUP mDNSResponder; /usr/bin/killall mDNSResponder; /usr/bin/killall mDNSResponderHelper; exit $r\" with prompt \"{prompt}\" with administrator privileges\nend run"
    );
    let ok = Command::new("/usr/bin/osascript").arg("-e").arg(script).arg(&tmp).status().map(|s| s.success()).unwrap_or(false);
    let _ = std::fs::remove_file(&tmp);
    if ok { Ok(()) } else { Err("관리자 권한을 받지 못해 hosts 파일을 바꾸지 못했습니다.".into()) }
}

// ---------------------------------------------------------------- app location, login item, single instance

/// …/TalkNap.app when running from a bundle.
pub fn bundle_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    let app = exe.parent()?.parent()?.parent()?.to_path_buf();
    (app.extension().map(|e| e == "app").unwrap_or(false)).then_some(app)
}

pub fn in_applications(app: &Path) -> bool {
    let parent = app.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    parent == Path::new("/Applications") || parent == home().join("Applications")
}

/// Run from the disk image or Downloads: offer to copy into Applications (needed for updates and the login item).
/// Returns true when the copy was started and this instance should quit.
pub fn offer_move_to_applications() -> bool {
    let Some(here) = bundle_path() else { return false };
    if in_applications(&here) { return false; }
    if !crate::ui::ask(&crate::notices::move_to_applications(&place(&here))) {
        return false;
    }
    let system = Path::new("/Applications");
    let folder = if is_writable(system) { system.to_path_buf() } else { home().join("Applications") };
    let dest = folder.join(APP_NAME);
    let _ = std::fs::create_dir_all(&folder);
    if dest.exists() {
        // the copy there may be running (an older version): stop it first, or the copy opened below finds its
        // lock and only tells it "already running" while it goes on from the removed files (#18)
        stop_app(&dest, copy_running);
        let _ = Command::new("/bin/rm").arg("-rf").arg(&dest).status();
    }
    let copied = Command::new("/usr/bin/ditto").arg(&here).arg(&dest).status().map(|s| s.success()).unwrap_or(false);
    if !copied { crate::ui::error(&crate::notices::move_failed(&folder.display().to_string())); return false; }
    Command::new("/usr/bin/open").arg("-n").arg(&dest).spawn().is_ok()
}

/// Where `app` runs, for the move question: "디스크 이미지(TalkNap 2.7.1)", "다운로드 폴더", "~/Desktop/x" or "" when
/// unknown. An app opened from a quarantined place runs from a random copy (App Translocation): the original is
/// asked for.
fn place(app: &Path) -> String {
    let app = if app.to_string_lossy().contains("/AppTranslocation/") {
        match translocated_original(app) { Some(a) => a, None => return String::new() }
    } else {
        app.to_path_buf()
    };
    let Some(dir) = app.parent() else { return String::new() };
    if let Ok(rest) = dir.strip_prefix("/Volumes") {
        let Some(volume) = rest.iter().next().map(|v| v.to_string_lossy().into_owned()) else { return String::new() };
        let mounted_image = Command::new("/usr/bin/hdiutil").arg("info").output()
            .map(|o| String::from_utf8_lossy(&o.stdout).lines().any(|l| l.ends_with(&format!("\t/Volumes/{volume}"))))
            .unwrap_or(false);
        return if mounted_image { format!("디스크 이미지({volume})") } else { format!("외장 디스크({volume})") };
    }
    let home = home();
    for (folder, name) in [("Downloads", "다운로드 폴더"), ("Desktop", "데스크탑"), ("Documents", "문서 폴더")] {
        if dir == home.join(folder) { return name.into(); }
    }
    match dir.strip_prefix(&home) {
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => dir.display().to_string(),
    }
}

/// The path a translocated app was opened from (SecTranslocateCreateOriginalPathForURL, looked up at run time as it
/// isn't in the public headers).
fn translocated_original(app: &Path) -> Option<PathBuf> {
    use std::ffi::{c_void, CString};
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    type Original = unsafe extern "C" fn(*const c_void, *mut *const c_void) -> *const c_void;
    extern "C" {
        fn dlopen(path: *const std::ffi::c_char, mode: i32) -> *mut c_void;
        fn dlsym(handle: *mut c_void, name: *const std::ffi::c_char) -> *mut c_void;
        fn CFURLCreateFromFileSystemRepresentation(a: *const c_void, buf: *const u8, len: isize, dir: u8) -> *const c_void;
        fn CFURLGetFileSystemRepresentation(url: *const c_void, resolve: u8, buf: *mut u8, len: isize) -> u8;
        fn CFRelease(cf: *const c_void);
    }
    let lib = CString::new("/System/Library/Frameworks/Security.framework/Security").ok()?;
    let sym = CString::new("SecTranslocateCreateOriginalPathForURL").ok()?;
    let bytes = app.as_os_str().as_bytes();
    unsafe {
        let handle = dlopen(lib.as_ptr(), 1);
        if handle.is_null() { return None; }
        let f = dlsym(handle, sym.as_ptr());
        if f.is_null() { return None; }
        let f: Original = std::mem::transmute(f);
        let url = CFURLCreateFromFileSystemRepresentation(std::ptr::null(), bytes.as_ptr(), bytes.len() as isize, 1);
        if url.is_null() { return None; }
        let original = f(url, std::ptr::null_mut());
        CFRelease(url);
        if original.is_null() { return None; }
        let mut buf = vec![0u8; 4096];
        let ok = CFURLGetFileSystemRepresentation(original, 1, buf.as_mut_ptr(), buf.len() as isize) != 0;
        CFRelease(original);
        if !ok { return None; }
        buf.truncate(buf.iter().position(|&b| b == 0)?);
        Some(PathBuf::from(std::ffi::OsString::from_vec(buf)))
    }
}

fn is_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".talknap-{}", std::process::id()));
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(probe);
    ok
}

/// ~/Library/LaunchAgents/<label>.plist: ours is labelled BUNDLE_ID, KakaoAdHide's was OLD_BUNDLE_ID.
fn launch_agent_for(label: &str) -> PathBuf { home().join(format!("Library/LaunchAgents/{label}.plist")) }

fn launch_agent() -> PathBuf { launch_agent_for(BUNDLE_ID) }

pub fn login_item_enabled() -> bool { launch_agent().exists() }

/// The executable inside the bundle (CFBundleExecutable).
const EXECUTABLE: &str = "TalkNap";

/// What the LaunchAgent runs: the app's own executable, not `/usr/bin/open -a <app>`. macOS names a launch item
/// after its executable ("Allow in the Background" in System Settings > General > Login Items, and the "Background
/// Items Added" notification), so `open` showed up as an unknown "open" app. AssociatedBundleIdentifiers can't fix
/// that: macOS ignores it for an executable without a Team ID (self-signed). With the executable it shows
/// "TalkNap" (with a plain executable icon, for the same reason).
fn login_executable(app: &Path) -> PathBuf { app.join("Contents/MacOS").join(EXECUTABLE) }

/// The LaunchAgent that starts `app` at login. The app is then the launchd job itself, and launchd kills the rest
/// of the job's process group when it exits: AbandonProcessGroup keeps the update's swap script (REPLACE_SCRIPT,
/// started by the app just before it quits) running.
fn login_agent_plist(app: &Path) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>{BUNDLE_ID}</string>
<key>ProgramArguments</key><array><string>{}</string><string>--run</string></array>
<key>RunAtLoad</key><true/>
<key>AbandonProcessGroup</key><true/>
</dict></plist>
"#,
        xml_escape(&login_executable(app).display().to_string())
    )
}

/// Whether a LaunchAgent plist is the one login_agent_plist writes for `app` (a 2.7.0 test build's
/// `open -a` agent isn't: it is rewritten).
fn plist_points_to(plist: &str, app: &Path) -> bool { plist == login_agent_plist(app) }

pub fn set_login_item(on: bool) -> Result<(), String> {
    let path = launch_agent();
    if !on { let _ = std::fs::remove_file(&path); return Ok(()); }
    let app = bundle_path().ok_or("앱 위치를 알 수 없습니다.")?;
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&path, login_agent_plist(&app)).map_err(|e| e.to_string())
}

fn xml_escape(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") }

// ---------------------------------------------------------------- moving over from KakaoAdHide (2.6.0 and earlier)

/// True only for KakaoAdHide's bundle identifier: nothing else is ever removed as the old app.
fn is_old_app(bundle_id: &str) -> bool { bundle_id == OLD_BUNDLE_ID }

/// The app's CFBundleIdentifier ("" when it can't be read).
fn bundle_id_of(app: &Path) -> String {
    Command::new("/usr/bin/plutil").args(["-extract", "CFBundleIdentifier", "raw", "-o", "-"]).arg(app.join("Contents/Info.plist"))
        .stderr(std::process::Stdio::null()).output().ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

/// Crash reports of the old app: ~/Library/Logs/DiagnosticReports/KakaoAdHide-….ips (or KakaoAdHide_…).
fn is_old_crash_report(name: &str) -> bool {
    name.strip_prefix(OLD_NAME).is_some_and(|rest| rest.starts_with('-') || rest.starts_with('_'))
}

/// ~/Library/Application Support/CrashReporter/KakaoAdHide_<uuid>.plist
fn is_old_crash_reporter_plist(name: &str) -> bool {
    name.strip_prefix(OLD_NAME).is_some_and(|rest| rest.starts_with('_') && rest.ends_with(".plist"))
}

/// Moves `from` (a file or folder) to `to`, which must not exist: a rename (same disk), else a copy that is
/// removed again if it fails. True when `from` is now at `to`; `from` is left as it was otherwise.
fn move_item(from: &Path, to: &Path) -> bool {
    if std::fs::rename(from, to).is_ok() { return true; }
    let copied = Command::new("/usr/bin/ditto").arg(from).arg(to)
        .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
        .status().map(|s| s.success()).unwrap_or(false);
    if !copied {
        let _ = if to.is_dir() { std::fs::remove_dir_all(to) } else { std::fs::remove_file(to) };
        return false;
    }
    let _ = if from.is_dir() { std::fs::remove_dir_all(from) } else { std::fs::remove_file(from) };
    true
}

/// Moves settings.json and certs/ from the old data folder into ours, then removes the old folder (its server.log,
/// lock and hosts.new are dropped). What we already have wins: a settings.json or certs/ of ours is kept and the
/// old one dropped. If a move fails the old folder is kept, with the old certificate in it, and the move is tried
/// again at the next start.
fn move_old_data() {
    let (old, new) = (old_data_dir(), data_dir());
    if !old.is_absolute() || !old.is_dir() || old == new || old_copy_running() { return; }
    if std::fs::create_dir_all(&new).is_err() { return; }
    for name in ["certs", "settings.json"] {
        let (from, to) = (old.join(name), new.join(name));
        if std::fs::symlink_metadata(&from).is_err() || std::fs::symlink_metadata(&to).is_ok() { continue; }
        if !move_item(&from, &to) { return; }
    }
    let _ = std::fs::remove_dir_all(&old);
}

/// Stops and removes KakaoAdHide.app in /Applications and ~/Applications, if its bundle identifier is the old one.
fn remove_old_apps(running: &Path) {
    for folder in [PathBuf::from("/Applications"), home().join("Applications")] {
        let app = folder.join(OLD_APP_NAME);
        if !app.is_absolute() || app.as_path() == running || !app.is_dir() || !is_old_app(&bundle_id_of(&app)) { continue; }
        stop_app(&app, old_copy_running);
        let _ = std::fs::remove_dir_all(&app);
    }
}

/// Stops the copy running from `app`, if any, and waits until it has exited (`running` false: its lock released,
/// port 443 free) before its files are removed or another copy starts: up to 5 s after SIGTERM, then SIGKILL and
/// up to 2 s more.
fn stop_app(app: &Path, running: fn() -> bool) {
    let pattern = format!("^{}/Contents/MacOS/", regex_escape(&app.display().to_string()));
    let pkill = |signal: &str| Command::new("/usr/bin/pkill").args([signal, "-f", pattern.as_str()])
        .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
        .status().map(|s| s.success()).unwrap_or(false);
    if pkill("-TERM") && !wait_exit(running, 50) && pkill("-KILL") { wait_exit(running, 20); }
}

/// Waits (`tries` × 100 ms at most) until `running` is false. True once it is.
fn wait_exit(running: fn() -> bool, tries: u32) -> bool {
    for _ in 0..tries {
        if !running() { return true; }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    !running()
}

/// `s` as a literal in an extended regular expression (pkill -f).
fn regex_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if r"\.^$|?*+()[]{}".contains(c) { out.push('\\'); }
        out.push(c);
    }
    out
}

/// The login item (issue #15): KakaoAdHide's LaunchAgent opens the old app, which is gone after the update, so
/// it is replaced by ours. Ours is rewritten when it isn't what login_agent_plist writes for this app (the app was
/// moved, or an earlier build wrote it differently). With neither, the user turned it off: left off.
/// Login Items the user added in System Settings are not touched.
fn move_login_item(app: &Path) {
    let old = launch_agent_for(OLD_BUNDLE_ID);
    if old.exists() {
        // ours first: if it can't be written, the old one stays (it still says the user wants it on)
        if set_login_item(true).is_ok() { let _ = std::fs::remove_file(&old); }
    } else if let Ok(plist) = std::fs::read_to_string(launch_agent()) {
        if !plist_points_to(&plist, app) { let _ = set_login_item(true); }
    }
}

/// What macOS kept for the old bundle identifier and name: preferences, saved window state, caches, crash reports.
fn remove_old_traces() {
    let lib = home().join("Library");
    if !lib.is_absolute() { return; }
    let _ = std::fs::remove_file(lib.join(format!("Preferences/{OLD_BUNDLE_ID}.plist")));
    let _ = std::fs::remove_dir_all(lib.join(format!("Saved Application State/{OLD_BUNDLE_ID}.savedState")));
    let _ = std::fs::remove_dir_all(lib.join(format!("Caches/{OLD_BUNDLE_ID}")));
    let remove_matching = |dir: PathBuf, matches: fn(&str) -> bool| {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            if e.file_name().to_str().is_some_and(matches) { let _ = std::fs::remove_file(e.path()); }
        }
    };
    remove_matching(lib.join("Logs/DiagnosticReports"), is_old_crash_report);
    remove_matching(lib.join("Application Support/CrashReporter"), is_old_crash_reporter_plist);
}

/// Moves over from KakaoAdHide, at every start (each step first checks, cheaply, whether there is anything to do;
/// failures are silent and tried again next time): (1) the old app, (2) its data, (3) the login item, (4) what
/// macOS kept under the old names. Only for the app installed in Applications: a copy run from the disk image or a
/// bare binary (cargo run) changes nothing.
pub fn migrate_old() {
    let Some(app) = bundle_path().filter(|a| in_applications(a)) else { return };
    remove_old_apps(&app);
    move_old_data();
    move_login_item(&app);
    remove_old_traces();
}

/// What an interrupted update leaves next to the app (#19): REPLACE_SCRIPT's `.TalkNap.app.update-<pid>` and
/// `.TalkNap.app.previous-<pid>` (and the same with KakaoAdHide.app, for an update that renamed the app). Hidden, so
/// nobody would know. Removed at start unless the script that made them (pid in the name) still runs. Only next to
/// the app installed in Applications.
pub fn remove_update_leftovers() {
    let Some(app) = bundle_path().filter(|a| in_applications(a)) else { return };
    let Some(Ok(entries)) = app.parent().map(std::fs::read_dir) else { return };
    for e in entries.flatten() {
        let Some(pid) = e.file_name().to_str().and_then(leftover_pid) else { continue };
        if pid_alive(pid) { continue; }
        let path = e.path();
        if !path.is_absolute() { continue; }
        let is_dir = std::fs::symlink_metadata(&path).map(|m| m.is_dir()).unwrap_or(false);
        let _ = if is_dir { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
    }
}

/// The swap script's pid in the name of what it leaves (`.TalkNap.app.update-123`), None for any other name.
fn leftover_pid(name: &str) -> Option<i32> {
    [APP_NAME, OLD_APP_NAME].iter().find_map(|app| {
        let rest = name.strip_prefix('.')?.strip_prefix(app)?;
        let pid = rest.strip_prefix(".update-").or_else(|| rest.strip_prefix(".previous-"))?;
        if pid.is_empty() || !pid.bytes().all(|b| b.is_ascii_digit()) { return None; }
        pid.parse().ok().filter(|&p| p > 0)
    })
}

/// Whether process `pid` exists (also one of another user's: EPERM).
fn pid_alive(pid: i32) -> bool {
    extern "C" { fn kill(pid: i32, sig: i32) -> i32; }
    const EPERM: i32 = 1;
    let found = unsafe { kill(pid, 0) } == 0;
    found || std::io::Error::last_os_error().raw_os_error() == Some(EPERM)
}

/// Takes an exclusive lock on `f` without waiting: false when another process holds it.
fn lock(f: &std::fs::File) -> bool {
    use std::os::fd::AsRawFd;
    extern "C" { fn flock(fd: i32, op: i32) -> i32; }
    const LOCK_EX: i32 = 2; const LOCK_NB: i32 = 4;
    unsafe { flock(f.as_raw_fd(), LOCK_EX | LOCK_NB) == 0 }
}

/// KakaoAdHide's lock file (2.6.0 and earlier take the same kind of lock on it while they run), opened if it
/// exists. None when there is none or it can't be opened: then no old copy is counted as running.
fn open_old_lock() -> Option<std::fs::File> {
    let path = old_data_dir().join("lock");
    if !path.is_absolute() { return None; }
    std::fs::OpenOptions::new().write(true).open(path).ok()
}

/// A KakaoAdHide is running (holds its lock).
fn old_copy_running() -> bool { open_old_lock().is_some_and(|f| !lock(&f)) }

/// Whether a TalkNap (another process: this one hasn't taken the lock yet) holds our lock.
fn copy_running() -> bool {
    std::fs::File::open(data_dir().join("lock")).is_ok_and(|f| !lock(&f))
}

/// Held for the life of the process: a second instance finds it locked and quits. A running KakaoAdHide counts as
/// a first instance too (it serves the blank ad on port 443 with its own certificate): then this one quits, as a
/// second KakaoAdHide did. That only happens when this copy isn't the installed one (run from the disk image), or
/// when an old copy runs from somewhere else: migrate_old has stopped the installed old app and waited until it
/// exited (remove_old_apps: SIGTERM, up to 5 s, then SIGKILL, up to 2 s). The old lock, when there is one, is held
/// as well, so a KakaoAdHide started later quits.
pub fn single_instance() -> Option<std::fs::File> {
    let old = open_old_lock();
    if old.as_ref().is_some_and(|o| !lock(o)) { return None; }
    let _ = std::fs::create_dir_all(data_dir());
    let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(data_dir().join("lock")).ok()?;
    if !lock(&f) { return None; }   // `old` is closed here, unlocked: started_again looks at who holds it
    std::mem::forget(old);   // kept locked for the life of the process
    Some(f)
}

/// Started by hand while another copy holds the lock (#18). A TalkNap that answers (`signal_running`) says on
/// screen that it runs. The old KakaoAdHide never answers, nor does a TalkNap that hangs or predates the answer
/// (2.7.0): then this copy offers to stop it, or says where it runs. True once it was stopped: take the lock again.
pub fn started_again() -> bool {
    let (name, bundle_id, running): (&str, &str, fn() -> bool) = if copy_running() {
        let before = answered_at();
        signal_running();
        if wait_answer(&before) { return false; }
        ("TalkNap이", BUNDLE_ID, copy_running)
    } else if old_copy_running() {
        ("KakaoAdHide가", OLD_BUNDLE_ID, old_copy_running)
    } else {
        return true;   // it has just quit
    };
    let Some(app) = running_app(bundle_id) else {
        crate::ui::error(&crate::notices::other_copy_unknown(name));
        return false;
    };
    if !crate::ui::ask(&crate::notices::other_copy_running(name, &app.display().to_string())) { return false; }
    stop_app(&app, running);
    !running()
}

/// The running copy touches this file when it's told it was started again, so the new copy knows it answered.
fn answered_path() -> PathBuf { data_dir().join("answered") }

fn answered_at() -> Option<std::time::SystemTime> { std::fs::metadata(answered_path()).and_then(|m| m.modified()).ok() }

/// Waits up to 3 s for the running copy to answer (`answered_path` changes).
fn wait_answer(before: &Option<std::time::SystemTime>) -> bool {
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        let now = answered_at();
        if now.is_some() && now != *before { return true; }
    }
    false
}

/// Where another running process with `bundle_id` was started from: its .app (None for a bare binary).
fn running_app(bundle_id: &str) -> Option<PathBuf> {
    use objc2_app_kit::NSRunningApplication;
    use objc2_foundation::NSString;
    extern "C" { fn proc_pidpath(pid: i32, buf: *mut u8, size: u32) -> i32; }
    let me = std::process::id() as i32;
    NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(bundle_id)).iter()
        .map(|a| a.processIdentifier())
        .filter(|&pid| pid != me)
        .find_map(|pid| {
            let mut buf = [0u8; 4096];
            let n = unsafe { proc_pidpath(pid, buf.as_mut_ptr(), buf.len() as u32) };
            let exe = PathBuf::from(String::from_utf8_lossy(buf.get(..usize::try_from(n).ok()?)?).into_owned());
            let app = exe.parent()?.parent()?.parent()?.to_path_buf();
            app.extension().is_some_and(|e| e == "app").then_some(app)
        })
}

// ---------------------------------------------------------------- started again
//
// Opening TalkNap.app again from Finder, Launchpad or Spotlight while it runs starts no second process: macOS
// tells the running one, which tao gives as Event::Reopen. A copy started from another place (the disk image,
// Downloads) or with `open -n` is a second process: it can't take the lock and tells the running copy with a
// distributed notification instead.

/// The distributed notification a second copy posts (`signal_running`) and the running copy waits for.
const SHOW_NOTIFICATION: &str = "io.github.pandemoniummm.TalkNap.show";

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFNotificationCenterGetDistributedCenter() -> *const std::ffi::c_void;
    fn CFNotificationCenterAddObserver(center: *const std::ffi::c_void, observer: *const std::ffi::c_void,
        callback: extern "C" fn(*const std::ffi::c_void, *const std::ffi::c_void, *const std::ffi::c_void, *const std::ffi::c_void, *const std::ffi::c_void),
        name: *const std::ffi::c_void, object: *const std::ffi::c_void, behavior: isize);
    fn CFNotificationCenterPostNotification(center: *const std::ffi::c_void, name: *const std::ffi::c_void,
        object: *const std::ffi::c_void, user_info: *const std::ffi::c_void, deliver_immediately: u8);
}

/// What `watch_show_event` was given, called from the main run loop.
static ON_SHOW: std::sync::OnceLock<std::sync::Mutex<Box<dyn Fn() + Send>>> = std::sync::OnceLock::new();

/// Calls `on_show` each time another copy is started while this one runs (`signal_running`). Call on the main
/// thread before the event loop runs: the notification comes on the main run loop.
pub fn watch_show_event(on_show: impl Fn() + Send + 'static) {
    extern "C" fn shown(_: *const std::ffi::c_void, _: *const std::ffi::c_void, _: *const std::ffi::c_void,
                        _: *const std::ffi::c_void, _: *const std::ffi::c_void) {
        let _ = std::fs::write(answered_path(), b"");   // tells the new copy this one answered (started_again)
        if let Some(f) = ON_SHOW.get().and_then(|m| m.lock().ok()) { f(); }
    }
    if ON_SHOW.set(std::sync::Mutex::new(Box::new(on_show))).is_err() { return; }
    const DELIVER_IMMEDIATELY: isize = 4;   // CFNotificationSuspensionBehaviorDeliverImmediately
    let name = objc2_foundation::NSString::from_str(SHOW_NOTIFICATION);
    unsafe {
        CFNotificationCenterAddObserver(CFNotificationCenterGetDistributedCenter(), std::ptr::null(), shown,
            objc2::rc::Retained::as_ptr(&name).cast(), std::ptr::null(), DELIVER_IMMEDIATELY);
    }
}

/// Tells the running copy that the app was started again (it answers on screen).
pub fn signal_running() {
    let name = objc2_foundation::NSString::from_str(SHOW_NOTIFICATION);
    unsafe {
        CFNotificationCenterPostNotification(CFNotificationCenterGetDistributedCenter(),
            objc2::rc::Retained::as_ptr(&name).cast(), std::ptr::null(), std::ptr::null(), 1);
    }
}

pub fn open_url(url: &str) { let _ = Command::new("/usr/bin/open").arg(url).spawn(); }

// ---------------------------------------------------------------- first run, uninstall

pub fn first_run() {
    if get("SetupDone").is_none() {
        set("SetupDone", Some("1"));
        if bundle_path().map(|a| in_applications(&a)).unwrap_or(false) { let _ = set_login_item(true); }
    }
}

pub fn uninstall(_quiet: bool) -> Result<(), String> {
    let r = setup::undo();
    let _ = set_login_item(false);
    let _ = std::fs::remove_file(launch_agent_for(OLD_BUNDLE_ID));
    for dir in [data_dir(), old_data_dir()] {
        if dir.is_absolute() { let _ = std::fs::remove_dir_all(dir); }
    }
    if let Some(app) = bundle_path() {
        let _ = Command::new("/usr/bin/osascript")
            .arg("-e").arg("on run argv\n tell application \"Finder\" to delete (POSIX file (item 1 of argv) as alias)\nend run")
            .arg(&app).status();
    }
    r
}

// ---------------------------------------------------------------- updates

pub fn can_update_in_place() -> bool {
    bundle_path().map(|a| in_applications(&a) && is_writable(a.parent().unwrap())).unwrap_or(false)
}

/// Mounts the disk image read-only and invisibly, copies TalkNap.app out and checks it: our bundle identifier and
/// certificate, version equal to the feed's, and a valid code signature. Detaches before returning.
pub fn extract_verified_app(dmg: &Path, work: &Path, version: &str) -> Result<PathBuf, VerifyError> {
    let bad = |why: &str| VerifyError::BadPackage(why.to_string());
    let mount = work.join("mount");
    std::fs::create_dir_all(&mount).map_err(|e| bad(&e.to_string()))?;
    if !attach_image(dmg, &mount) { return Err(bad("디스크 이미지를 열지 못했습니다")); }
    let result = (|| {
        let source = mount.join(APP_NAME);
        let meta = std::fs::symlink_metadata(&source).map_err(|_| bad("앱이 없습니다"))?;
        if !meta.is_dir() { return Err(bad("앱이 없습니다")); }
        let copy = work.join(APP_NAME);
        let ok = Command::new("/usr/bin/ditto").arg("--noqtn").arg(&source).arg(&copy).status().map(|s| s.success()).unwrap_or(false);
        if !ok { return Err(bad("앱을 복사하지 못했습니다")); }
        let plist = copy.join("Contents/Info.plist");
        let read = |key: &str| Command::new("/usr/bin/plutil").args(["-extract", key, "raw", "-o", "-"]).arg(&plist)
            .output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        if read("CFBundleIdentifier") != BUNDLE_ID { return Err(bad("번들 ID가 다릅니다")); }
        if read("CFBundleShortVersionString") != version { return Err(bad("버전이 다릅니다")); }
        let signed = Command::new("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict"]).arg(format!("-R={}", requirement(BUNDLE_ID, SIGNING_CERT_SHA1))).arg(&copy)
            .stderr(std::process::Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
        if !signed { return Err(bad("코드 서명이 맞지 않습니다")); }
        Ok(copy)
    })();
    detach_image(&mount);
    result
}

fn quietly(cmd: &mut Command) -> bool {
    cmd.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().map(|s| s.success()).unwrap_or(false)
}

/// Mounts read-only and hidden from Finder. `diskutil image` where macOS has it (hdiutil attach is deprecated
/// there), hdiutil on older systems.
fn attach_image(dmg: &Path, mount: &Path) -> bool {
    quietly(Command::new("/usr/sbin/diskutil").args(["image", "attach", "--readOnly", "--nobrowse", "--mountPoint"]).arg(mount).arg(dmg))
        || quietly(Command::new("/usr/bin/hdiutil")
            .args(["attach", "-nobrowse", "-readonly", "-noautoopen", "-noverify", "-mountpoint"]).arg(mount).arg(dmg))
}

fn detach_image(mount: &Path) {
    let _ = quietly(Command::new("/usr/sbin/diskutil").arg("eject").arg(mount))
        || quietly(Command::new("/usr/bin/hdiutil").arg("detach").arg(mount))
        || quietly(Command::new("/usr/bin/hdiutil").args(["detach", "-force"]).arg(mount));
}

/// Swaps the app once the running copy (pid) has exited, putting the old one back if the swap fails, then
/// stops any other copy still running from the old files and opens whichever is in place. Arguments: pid, new app,
/// where it goes, work folder (removed at the end).
const REPLACE_SCRIPT: &str = r#"#!/bin/bash
pid="$1"; src="$2"; dst="$3"; work="$4"
for _ in $(seq 1 300); do kill -0 "$pid" 2>/dev/null || break; sleep 0.2; done
sleep 0.3
dir="$(dirname "$dst")"; name="$(basename "$dst")"
staged="$dir/.$name.update-$$"; previous="$dir/.$name.previous-$$"
ok=0
if /usr/bin/ditto "$src" "$staged"; then
  # one step where the volume can (APFS): the app's place is never empty, even if the power goes now (#19)
  if [ -d "$dst" ] && "$staged/Contents/MacOS/TalkNap" --swap-app "$staged" "$dst" </dev/null >/dev/null 2>&1; then ok=1
  elif [ ! -e "$dst" ] || /bin/mv "$dst" "$previous"; then
    if /bin/mv "$staged" "$dst"; then ok=1; /bin/rm -rf "$previous"
    elif [ -e "$previous" ]; then /bin/mv "$previous" "$dst"; fi
  fi
fi
/bin/rm -rf "$staged"   # after a swap: the old app
# a copy still running from the old files (update started from the command line) would keep the old version
/usr/bin/pkill -f "^$dst/Contents/MacOS/" 2>/dev/null && sleep 1
/usr/bin/open "$dst"
/bin/rm -rf "$work"
"#;

/// `--swap-app <a> <b>`: swaps two folders in one step (renamex_np with RENAME_SWAP, APFS), so the installed app's
/// place is never empty during an update (#19). REPLACE_SCRIPT runs it from the new app, so a later version must
/// keep the option: an older app's script calls it. An error where the volume can't swap: the script then moves the
/// two one after the other.
pub fn swap_apps(a: &Path, b: &Path) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    extern "C" { fn renamex_np(from: *const std::ffi::c_char, to: *const std::ffi::c_char, flags: u32) -> i32; }
    const RENAME_SWAP: u32 = 0x2;
    let c = |p: &Path| std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(|_| std::io::Error::from(std::io::ErrorKind::InvalidInput));
    if !a.is_dir() || !b.is_dir() { return Err(std::io::ErrorKind::NotFound.into()); }
    let (a, b) = (c(a)?, c(b)?);
    if unsafe { renamex_np(a.as_ptr(), b.as_ptr(), RENAME_SWAP) } == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}

/// Downloads, verifies and hands over to a script that swaps the app once this process has exited (restoring
/// the old one if the swap fails) and opens it. The caller quits on Ok.
pub fn install_update(r: &Release) -> Result<(), crate::updater::InstallError> {
    use crate::updater::InstallError;
    let app = bundle_path().filter(|_| can_update_in_place()).ok_or(InstallError::NotInApplications)?;
    let work = std::env::temp_dir().join(format!("TalkNap-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| InstallError::Io(e.to_string()))?;
    let dmg = work.join(UPDATE_ASSET);
    crate::updater::download(r, &dmg)?;
    feed::verify_release_file(r, &dmg).map_err(InstallError::Verify)?;
    hand_over(&dmg, &work, &r.version, &app, std::process::id(), REPLACE_SCRIPT)
}

/// The part of install_update after the download and feed check: checks the app in the disk image
/// (extract_verified_app), writes `script` (REPLACE_SCRIPT, or for a test a copy that opens nothing) to the work
/// folder and starts it to swap the installed `app` once process `wait_pid` has exited. The script removes `work`.
fn hand_over(dmg: &Path, work: &Path, version: &str, app: &Path, wait_pid: u32, script: &str) -> Result<(), crate::updater::InstallError> {
    use crate::updater::InstallError;
    let new_app = extract_verified_app(dmg, work, version).map_err(InstallError::Verify)?;
    let script_path = work.join("replace.sh");
    std::fs::write(&script_path, script).map_err(|e| InstallError::Io(e.to_string()))?;
    Command::new("/bin/bash")
        .arg(&script_path).arg(wait_pid.to_string()).arg(&new_app).arg(app).arg(work)
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
        .spawn().map_err(|e| InstallError::Io(e.to_string()))?;
    Ok(())
}

/// For the release workflow: the next-*.json entry and disk image, checked with the same code users run.
pub fn verify_package(r: &Release, dmg: &Path) -> Result<(), VerifyError> {
    r.check_url()?;
    feed::verify_release_file(r, dmg)?;
    let work = std::env::temp_dir().join(format!("TalkNap-verify-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| VerifyError::BadPackage(e.to_string()))?;
    let r = extract_verified_app(dmg, &work, &r.version).map(|_| ());
    let _ = std::fs::remove_dir_all(&work);
    r
}

// ---------------------------------------------------------------- KakaoTalk active or not (the menu button dims)

const KAKAO_BUNDLE_ID: &str = "com.kakao.KakaoTalkMac";

/// When started by hand (after installing, or from Applications), also starts KakaoTalk unless it already runs,
/// so it fetches the blank ad right away. At login KakaoTalk starts (or not) by its own setting.
pub fn start_kakao(at_sign_in: bool) {
    use objc2_app_kit::NSRunningApplication;
    use objc2_foundation::NSString;
    if at_sign_in { return; }
    let running = NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(KAKAO_BUNDLE_ID));
    if running.count() > 0 { return; }
    // nothing happens if KakaoTalk isn't installed
    let _ = Command::new("/usr/bin/open").args(["-b", KAKAO_BUNDLE_ID]).spawn();
}

/// The menu's "restart KakaoTalk": quits it as Cmd-Q would and starts it again once it has exited (or just starts
/// it), so it fetches the blank ad anew. In the background: KakaoTalk may take a moment to quit.
pub fn restart_kakao() {
    use objc2_app_kit::NSRunningApplication;
    use objc2_foundation::NSString;
    let running = NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(KAKAO_BUNDLE_ID));
    let pids: Vec<i32> = running.iter().map(|a| { a.terminate(); a.processIdentifier() }).collect();
    std::thread::spawn(move || {
        extern "C" { fn kill(pid: i32, sig: i32) -> i32; }
        // up to 15 s for it to exit (it may ask something first); then start it whatever happened
        for _ in 0..60 {
            if pids.iter().all(|&p| unsafe { kill(p, 0) } != 0) { break; }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        let _ = Command::new("/usr/bin/open").args(["-b", KAKAO_BUNDLE_ID]).spawn();
    });
}

/// KakaoTalk's process id while it is the active app, 0 otherwise.
static KAKAO_PID: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// Tells the server whether KakaoTalk's main window is in front, as KakaoTalk dims its sidebar icons otherwise:
/// another app in front (NSWorkspace's activation notification), or one of KakaoTalk's other windows (a chat
/// room, settings). Those are told apart by the window list, checked every 250 ms but only while KakaoTalk is the
/// active app: its main window is the one as wide as the blank ad (`server::ad_width`). Window titles would say
/// it directly but need the Screen Recording permission. Call on the main thread.
pub fn watch_kakao_active() {
    use block2::RcBlock;
    use objc2_app_kit::{NSWorkspace, NSWorkspaceDidActivateApplicationNotification};
    use objc2_foundation::NSNotification;
    use std::ptr::NonNull;
    use std::sync::atomic::Ordering;
    fn note() {
        let front = NSWorkspace::sharedWorkspace().frontmostApplication();
        let pid = front.filter(|a| a.bundleIdentifier().is_some_and(|s| s.to_string() == KAKAO_BUNDLE_ID))
            .map(|a| a.processIdentifier()).unwrap_or(0);
        KAKAO_PID.store(pid, Ordering::SeqCst);
        crate::server::set_kakao_active(pid != 0 && main_window_in_front(pid));
    }
    let block = RcBlock::new(|_: NonNull<NSNotification>| note());
    let center = NSWorkspace::sharedWorkspace().notificationCenter();
    let observer = unsafe {
        center.addObserverForName_object_queue_usingBlock(Some(NSWorkspaceDidActivateApplicationNotification), None, None, &block)
    };
    std::mem::forget(observer);   // kept for the app's lifetime
    note();
    std::thread::spawn(|| loop {
        std::thread::sleep(std::time::Duration::from_millis(250));
        let pid = KAKAO_PID.load(Ordering::SeqCst);
        if pid != 0 { crate::server::set_kakao_active(main_window_in_front(pid)); }
    });
}

// ---------------------------------------------------------------- hosts file and network changes

/// Calls `on_change` (from a background thread) shortly after the hosts file is written, replaced, renamed or
/// removed (editors and security tools may swap the file rather than write it). A kqueue watch on the file:
/// after it was replaced or removed, the new file is watched (looked for every 5 s while there is none, and
/// looked at once it is back).
pub fn watch_hosts(on_change: impl Fn() + Send + 'static) {
    watch_file(PathBuf::from(hosts::HOSTS_PATH), std::time::Duration::from_secs(2), std::time::Duration::from_secs(5), on_change);
}

/// `watch_hosts` for any file: `on_change` comes `settle` after the first event of a change. While the file is
/// missing it is looked for every `retry`; `on_change` comes again when it is back.
fn watch_file(path: PathBuf, settle: std::time::Duration, retry: std::time::Duration, on_change: impl Fn() + Send + 'static) {
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::OpenOptionsExt;
    #[repr(C)]
    struct KEvent { ident: usize, filter: i16, flags: u16, fflags: u32, data: isize, udata: *mut std::ffi::c_void }
    #[repr(C)]
    struct Timespec { sec: isize, nsec: isize }
    extern "C" {
        fn kqueue() -> i32;
        fn kevent(kq: i32, changes: *const KEvent, nchanges: i32, events: *mut KEvent, nevents: i32, timeout: *const Timespec) -> i32;
    }
    const O_EVTONLY: i32 = 0x8000;   // watch only: doesn't keep the volume from unmounting
    const EVFILT_VNODE: i16 = -4;
    const EV_ADD: u16 = 0x1; const EV_CLEAR: u16 = 0x20;
    const NOTE_DELETE: u32 = 0x1; const NOTE_WRITE: u32 = 0x2; const NOTE_EXTEND: u32 = 0x4; const NOTE_ATTRIB: u32 = 0x8;
    const NOTE_RENAME: u32 = 0x20; const NOTE_REVOKE: u32 = 0x40;
    const GONE: u32 = NOTE_DELETE | NOTE_RENAME | NOTE_REVOKE;
    let kq = unsafe { kqueue() };
    if kq < 0 { return; }
    let mut missing = false;
    std::thread::spawn(move || loop {
        let Ok(file) = std::fs::OpenOptions::new().read(true).custom_flags(O_EVTONLY).open(&path) else {
            missing = true;
            std::thread::sleep(retry);
            continue;
        };
        let watch = KEvent {
            ident: file.as_raw_fd() as usize, filter: EVFILT_VNODE, flags: EV_ADD | EV_CLEAR,
            fflags: NOTE_DELETE | NOTE_WRITE | NOTE_EXTEND | NOTE_ATTRIB | NOTE_RENAME | NOTE_REVOKE, data: 0, udata: std::ptr::null_mut(),
        };
        if unsafe { kevent(kq, &watch, 1, std::ptr::null_mut(), 0, std::ptr::null()) } < 0 { return; }
        // written while it was missing (deleted, then a new one made later): nothing told us
        if std::mem::take(&mut missing) { on_change(); }
        loop {
            let mut ev = KEvent { ident: 0, filter: 0, flags: 0, fflags: 0, data: 0, udata: std::ptr::null_mut() };
            let n = unsafe { kevent(kq, std::ptr::null(), 0, &mut ev, 1, std::ptr::null()) };
            // a broken queue would fail again at once: stop rather than spin (the 10-minute check still runs)
            if n < 0 && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted { return; }
            if n <= 0 { continue; }
            // one change is often several events: let the writer finish, then look once
            std::thread::sleep(settle);
            let mut gone = ev.fflags & GONE != 0;
            let now = Timespec { sec: 0, nsec: 0 };
            while unsafe { kevent(kq, std::ptr::null(), 0, &mut ev, 1, &now) } > 0 { gone |= ev.fflags & GONE != 0; }
            on_change();
            if gone { break; }   // closing the file below drops its watch; the new file is watched next
        }
        drop(file);
    });
}

/// Calls `on_change` (from a background thread) when a network address comes or goes, e.g. joining another
/// network or a VPN connecting, which may put its own name resolution in front of the hosts file. Read from a
/// routing socket; route and neighbour updates, which come all the time, are left out.
pub fn watch_network(on_change: impl Fn() + Send + Sync + 'static) {
    extern "C" {
        fn socket(domain: i32, kind: i32, protocol: i32) -> i32;
        fn read(fd: i32, buf: *mut std::ffi::c_void, len: usize) -> isize;
    }
    const PF_ROUTE: i32 = 17; const SOCK_RAW: i32 = 3;
    let fd = unsafe { socket(PF_ROUTE, SOCK_RAW, 0) };
    if fd < 0 { return; }
    std::thread::spawn(move || {
        let mut buf = vec![0u8; 4096];
        loop {
            let n = unsafe { read(fd, buf.as_mut_ptr().cast(), buf.len()) };
            if n < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted { continue; }
            if n <= 0 { return; }
            if address_changed(&buf[..n as usize]) { on_change(); }
        }
    });
}

/// Whether a routing socket message says an address was added or removed (rt_msghdr: length u16, version u8,
/// type u8, …; RTM_NEWADDR 0xc, RTM_DELADDR 0xd).
fn address_changed(msg: &[u8]) -> bool { matches!(msg.get(3), Some(0xc | 0xd)) }

/// Whether KakaoTalk's frontmost window is its main window. True when that can't be told (the blank ad hasn't
/// said its width yet, or KakaoTalk shows no window), so the button then just follows the active app.
fn main_window_in_front(pid: i32) -> bool {
    let width = crate::server::ad_width() as f64;
    if width == 0.0 { return true; }
    let windows = app_windows(pid);
    let Some(&(front, _)) = windows.first() else { return true };
    // the lowest window number if several are as wide (the main window is usually KakaoTalk's first)
    let main = windows.iter().filter(|w| (w.1 - width).abs() < 1.5).map(|w| w.0).min();
    main == Some(front)
}

/// The on-screen normal windows (layer 0) of process `pid`, front to back: (window number, width in points).
fn app_windows(pid: i32) -> Vec<(i64, f64)> {
    use objc2::rc::{autoreleasepool, Retained};
    use objc2::runtime::AnyObject;
    use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString};
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" { fn CGWindowListCopyWindowInfo(option: u32, relative_to: u32) -> *mut AnyObject; }
    const ON_SCREEN_ONLY: u32 = 1 << 0;
    const EXCLUDE_DESKTOP: u32 = 1 << 4;
    autoreleasepool(|_| {
        let ptr = unsafe { CGWindowListCopyWindowInfo(ON_SCREEN_ONLY | EXCLUDE_DESKTOP, 0) };
        // a CFArray of CFDictionary (toll-free bridged), owned by us (a Copy function)
        let Some(list) = (unsafe { Retained::<NSArray<NSDictionary<NSString, AnyObject>>>::from_raw(ptr.cast()) }) else { return Vec::new() };
        let number = |d: &NSDictionary<NSString, AnyObject>, key: &str| {
            d.objectForKey(&NSString::from_str(key)).and_then(|v| v.downcast::<NSNumber>().ok())
        };
        list.iter().filter_map(|d| {
            if number(&d, "kCGWindowOwnerPID")?.intValue() != pid || number(&d, "kCGWindowLayer")?.intValue() != 0 { return None; }
            let bounds = d.objectForKey(&NSString::from_str("kCGWindowBounds"))?.downcast::<NSDictionary>().ok()?;
            let width = bounds.objectForKey(&NSString::from_str("Width"))?.downcast::<NSNumber>().ok()?.doubleValue();
            Some((number(&d, "kCGWindowNumber")?.longLongValue(), width))
        }).collect()
    })
}

// ---------------------------------------------------------------- notifications (Notification Center)

mod notify {
    use objc2::rc::Retained;
    use objc2::runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject};
    use objc2::{define_class, msg_send, AllocAnyThread};
    use objc2_foundation::{NSArray, NSBundle, NSError, NSSet, NSString};
    use objc2_user_notifications::*;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Duration;
    use std::sync::Mutex;

    pub type OnClick = Box<dyn Fn(Option<String>) + Send>;
    static NEXT: AtomicU64 = AtomicU64::new(0);
    /// What to do when a shown notification (by request id) or one of its buttons is clicked.
    static CLICKS: Mutex<Option<HashMap<String, OnClick>>> = Mutex::new(None);
    /// When the user last answered one of our notifications (clicked it, a button, or closed it).
    static LAST_RESPONSE: Mutex<Option<std::time::Instant>> = Mutex::new(None);

    /// Whether a notification was answered within the last second. Clicking one makes macOS bring the app
    /// forward with a reopen event right after the answer (24-29 ms later, measured): that isn't the app started
    /// again.
    pub fn just_answered() -> bool {
        LAST_RESPONSE.lock().ok().and_then(|t| *t).is_some_and(|t| t.elapsed() < Duration::from_secs(1))
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "TalkNapNotificationDelegate"]
        struct Delegate;

        unsafe impl NSObjectProtocol for Delegate {}

        unsafe impl UNUserNotificationCenterDelegate for Delegate {
            // shown as a banner even while TalkNap counts as the active app (its menu is open)
            #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
            fn will_present(&self, _c: &UNUserNotificationCenter, _n: &UNNotification,
                            done: &block2::DynBlock<dyn Fn(UNNotificationPresentationOptions)>) {
                done.call((UNNotificationPresentationOptions::Banner | UNNotificationPresentationOptions::List,));
            }

            #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
            fn did_receive(&self, _c: &UNUserNotificationCenter, response: &UNNotificationResponse, done: &block2::DynBlock<dyn Fn()>) {
                let id = response.notification().request().identifier().to_string();
                let action = response.actionIdentifier().to_string();
                if let Ok(mut t) = LAST_RESPONSE.lock() { *t = Some(std::time::Instant::now()); }
                let f = CLICKS.lock().ok().and_then(|mut g| g.as_mut().and_then(|m| m.remove(&id)));
                if let Some(f) = f {
                    let default = unsafe { UNNotificationDefaultActionIdentifier }.to_string();
                    if action == default { f(None) } else if !action.contains("Dismiss") { f(Some(action)) }
                }
                done.call(());
            }
        }
    );

    /// Notification Center needs an app bundle: false when run from a bare binary (cargo run, tests).
    fn in_bundle() -> bool { NSBundle::mainBundle().bundleIdentifier().is_some() }

    /// Asks for permission (macOS asks the user once) and registers the sets of notification buttons this app
    /// uses: a notification shows buttons only when its set was registered. Call once at start, on the main thread.
    pub fn register(sets: &[&[(&str, &str)]]) {
        if !in_bundle() { return; }
        let center = UNUserNotificationCenter::currentNotificationCenter();
        let delegate: Retained<Delegate> = unsafe { msg_send![Delegate::alloc(), init] };
        center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        std::mem::forget(delegate);   // the center holds its delegate weakly: kept for the app's lifetime
        let categories: Vec<Retained<UNNotificationCategory>> = sets.iter().map(|buttons| {
            let actions: Vec<Retained<UNNotificationAction>> = buttons.iter().map(|(label, id)| {
                UNNotificationAction::actionWithIdentifier_title_options(&NSString::from_str(id), &NSString::from_str(label), UNNotificationActionOptions::empty())
            }).collect();
            UNNotificationCategory::categoryWithIdentifier_actions_intentIdentifiers_options(
                &NSString::from_str(&category_id(buttons)), &NSArray::from_retained_slice(&actions), &NSArray::new(), UNNotificationCategoryOptions::empty())
        }).collect();
        center.setNotificationCategories(&NSSet::from_retained_slice(&categories));
        let answered = block2::RcBlock::new(|_granted: Bool, _e: *mut NSError| {});
        center.requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound, &answered);
    }

    /// Whether a notification would show now: allowed, with alerts on. Asked each time (the user can turn them
    /// off in System Settings at any moment); false if there's no answer within a second.
    fn alerts_on() -> bool {
        let (tx, rx) = std::sync::mpsc::channel();
        let got = block2::RcBlock::new(move |s: std::ptr::NonNull<UNNotificationSettings>| {
            let s = unsafe { s.as_ref() };
            let allowed = matches!(s.authorizationStatus(), UNAuthorizationStatus::Authorized | UNAuthorizationStatus::Provisional);
            let _ = tx.send(allowed && s.alertSetting() == UNNotificationSetting::Enabled);
        });
        UNUserNotificationCenter::currentNotificationCenter().getNotificationSettingsWithCompletionHandler(&got);
        rx.recv_timeout(Duration::from_secs(1)).unwrap_or(false)
    }

    pub(super) fn category_id(buttons: &[(&str, &str)]) -> String {
        buttons.iter().map(|(_, id)| *id).collect::<Vec<_>>().join("-")
    }

    /// Shows a notification; false when it wouldn't show (not allowed, not answered yet, or alerts turned off),
    /// so the caller shows a dialog instead. `buttons` must be one of the sets given to `register` (or empty).
    pub fn show(title: &str, text: &str, buttons: &[(&str, &str)], on_click: Option<OnClick>) -> bool {
        if !in_bundle() || !alerts_on() { return false; }
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(title));
        content.setBody(&NSString::from_str(text));
        if !buttons.is_empty() { content.setCategoryIdentifier(&NSString::from_str(&category_id(buttons))); }
        let id = format!("talknap-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst));
        if let Some(f) = on_click {
            if let Ok(mut g) = CLICKS.lock() { g.get_or_insert_with(HashMap::new).insert(id.clone(), f); }
        }
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(&NSString::from_str(&id), &content, None);
        UNUserNotificationCenter::currentNotificationCenter().addNotificationRequest_withCompletionHandler(&request, None);
        true
    }
}

/// Whether macOS's reopen event (tao's Event::Reopen) came from clicking one of our notifications rather than
/// the app being opened again.
pub fn reopen_from_notification() -> bool { notify::just_answered() }

/// Registers the app for notifications (macOS asks the user once) with every set of notification buttons.
pub fn register_notifications() {
    notify::register(crate::notices::BUTTON_SETS);
}

/// Shows a notification in Notification Center: `title`, then `text`. `on_click` gets the clicked button's id,
/// or None for the notification itself. False if it can't be shown (not allowed): show a dialog then.
pub fn notify(title: &str, text: &str, buttons: &[(&str, &str)], on_click: Option<Box<dyn Fn(Option<String>) + Send>>) -> bool {
    debug_assert!(buttons.is_empty() || crate::notices::BUTTON_SETS.contains(&buttons), "buttons not registered: {buttons:?}");
    notify::show(title, text, buttons, on_click)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn place_names_the_folder() {
        assert_eq!(place(&home().join("Downloads/TalkNap.app")), "다운로드 폴더");
        assert_eq!(place(&home().join("Desktop/TalkNap.app")), "데스크탑");
        assert_eq!(place(&home().join("Desktop/x/TalkNap.app")), "~/Desktop/x");
        assert_eq!(place(Path::new("/opt/apps/TalkNap.app")), "/opt/apps");
        assert_eq!(place(Path::new("/Volumes/NoSuchVolume-talknap/TalkNap.app")), "외장 디스크(NoSuchVolume-talknap)");
    }

    #[test]
    fn update_leftover_names() {
        assert_eq!(leftover_pid(".TalkNap.app.update-123"), Some(123));
        assert_eq!(leftover_pid(".TalkNap.app.previous-45"), Some(45));
        assert_eq!(leftover_pid(".KakaoAdHide.app.update-6"), Some(6));
        for other in ["TalkNap.app", ".TalkNap.app", ".TalkNap.app.update-", ".TalkNap.app.update-12a", ".TalkNap.app.update-0",
                      ".TalkNap.app.update--1", ".Other.app.update-12", "TalkNap.app.update-12", ".TalkNap.app.backup-12"] {
            assert_eq!(leftover_pid(other), None, "{other}");
        }
    }

    #[test]
    fn sha1_hashes_from_find_certificate_listing() {
        let listing = "SHA-256 hash: 9F86D081884C7D659A2FEAA0C55AD015A3BF4F1B2B0B822CD15D6C15B0F00A08\n\
                       SHA-1 hash: A94A8FE5CCB19BA61C4C0873D391E987982FBBD3\n\
                       keychain: \"/Users/u/Library/Keychains/login.keychain-db\"\n\
                       attributes:\n    \"alis\"<blob>=\"TalkNap local ad server\"\n\
                       SHA-256 hash: 60303AE22B998861BCE3B28F33EEC1BE758A213C86C93C076DBE9F558C11C752\n\
                       SHA-1 hash: 356A192B7913B04C54574D18C28D46E6395428AB\n\
                       SHA-1 hash: \n";
        assert_eq!(sha1_hashes(listing), ["A94A8FE5CCB19BA61C4C0873D391E987982FBBD3", "356A192B7913B04C54574D18C28D46E6395428AB"]);
        assert!(sha1_hashes("").is_empty());
    }

    // The hosts watch, on a throwaway file: written in place (as `set_hosts` does), replaced by a rename (as
    // editors do), the new file written, removed, made again a while later, then written.
    #[test]
    fn file_watch_sees_writes_and_replacements() {
        use std::sync::mpsc;
        use std::time::Duration;
        let dir = std::env::temp_dir().join(format!("talknap-watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("hosts");
        std::fs::write(&file, "1").unwrap();
        let (tx, rx) = mpsc::channel();
        watch_file(file.clone(), Duration::from_millis(100), Duration::from_millis(100), move || { let _ = tx.send(()); });
        std::thread::sleep(Duration::from_millis(200));
        let changed = || rx.recv_timeout(Duration::from_secs(3)).is_ok();
        std::fs::write(&file, "2").unwrap();
        assert!(changed(), "written in place");
        std::fs::write(dir.join("hosts.new"), "3").unwrap();
        std::fs::rename(dir.join("hosts.new"), &file).unwrap();
        assert!(changed(), "replaced");
        std::thread::sleep(Duration::from_millis(200));
        std::fs::write(&file, "4").unwrap();
        assert!(changed(), "the new file written");
        std::fs::remove_file(&file).unwrap();
        assert!(changed(), "removed");
        std::thread::sleep(Duration::from_millis(500));   // missing for a few looks
        std::fs::write(dir.join("hosts.new"), "5").unwrap();   // appears whole: no look between create and write
        std::fs::rename(dir.join("hosts.new"), &file).unwrap();
        assert!(changed(), "made again later");
        std::thread::sleep(Duration::from_millis(200));
        std::fs::write(&file, "6").unwrap();
        assert!(changed(), "the remade file written");
        assert!(rx.recv_timeout(Duration::from_millis(500)).is_err(), "one call per change");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Each set of notification buttons is its own category (#31: a set that isn't registered shows no buttons).
    #[test]
    fn button_sets_are_separate_categories() {
        let ids: Vec<String> = crate::notices::BUTTON_SETS.iter().map(|s| notify::category_id(s)).collect();
        assert_eq!(ids, ["update-later", "setup-later"]);
    }

    #[test]
    fn only_address_messages_count_as_network_changes() {
        // rt_msghdr: length (2 bytes), version 5, type
        assert!(address_changed(&[0x60, 0, 5, 0xc]));    // RTM_NEWADDR
        assert!(address_changed(&[0x60, 0, 5, 0xd]));    // RTM_DELADDR
        assert!(!address_changed(&[0x60, 0, 5, 0x1]));   // RTM_ADD (a route)
        assert!(!address_changed(&[0x60, 0, 5, 0xe]));   // RTM_IFINFO
        assert!(!address_changed(&[0x60, 0]));
    }

    // The swap script, against throwaway folders: replaces the app after the given process has exited.
    #[test]
    fn replace_script_swaps_the_app() {
        let dir = std::env::temp_dir().join(format!("kah-replace-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (new, dst, work) = (dir.join("new/X.app"), dir.join("Applications/X.app"), dir.join("work"));
        for d in [&new, &dst, &work] { std::fs::create_dir_all(d).unwrap(); }
        std::fs::write(new.join("v"), "2").unwrap();
        std::fs::write(dst.join("v"), "1").unwrap();
        let script = work.join("replace.sh");
        std::fs::write(&script, REPLACE_SCRIPT.replace("/usr/bin/open", "true")).unwrap();
        let mut sleeper = Command::new("/bin/sleep").arg("1").spawn().unwrap();
        let pid = sleeper.id().to_string();
        let reaper = std::thread::spawn(move || sleeper.wait());   // a zombie would still answer kill -0
        let status = Command::new("/bin/bash").arg(&script).arg(&pid).arg(&new).arg(&dst).arg(&work).status().unwrap();
        let _ = reaper.join();
        assert!(status.success());
        assert_eq!(std::fs::read_to_string(dst.join("v")).unwrap(), "2");
        assert!(!work.exists());
        let leftovers: Vec<_> = std::fs::read_dir(dir.join("Applications")).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(leftovers.len(), 1, "{leftovers:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn swap_apps_swaps_in_place() {
        let dir = std::env::temp_dir().join(format!("kah-swap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (a, b) = (dir.join(".X.app.update-1"), dir.join("X.app"));
        for (d, v) in [(&a, "2"), (&b, "1")] { std::fs::create_dir_all(d).unwrap(); std::fs::write(d.join("v"), v).unwrap(); }
        swap_apps(&a, &b).unwrap();
        assert_eq!(std::fs::read_to_string(b.join("v")).unwrap(), "2");
        assert_eq!(std::fs::read_to_string(a.join("v")).unwrap(), "1");
        assert!(swap_apps(&dir.join("none"), &b).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn replace_script_calls_the_bundle_executable() {
        assert!(REPLACE_SCRIPT.contains(&format!("\"$staged/Contents/MacOS/{EXECUTABLE}\" --swap-app ")));
    }

    #[test]
    fn login_agent_plist_has_label_and_app() {
        let plist = login_agent_plist(Path::new("/Applications/TalkNap.app"));
        assert!(plist.contains("<key>Label</key><string>io.github.pandemoniummm.TalkNap</string>"), "{plist}");
        assert!(plist.contains("<array><string>/Applications/TalkNap.app/Contents/MacOS/TalkNap</string><string>--run</string></array>"));
        assert!(plist.contains("<key>RunAtLoad</key><true/>"));
        assert!(plist.contains("<key>AbandonProcessGroup</key><true/>"));
        assert!(!plist.contains("/usr/bin/open"));
    }

    #[test]
    fn login_executable_is_the_bundle_executable() {
        let plist = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/packaging/macos/Info.plist")).unwrap();
        assert!(plist.contains(&format!("<key>CFBundleExecutable</key>\n\t<string>{EXECUTABLE}</string>")), "{plist}");
    }

    #[test]
    fn login_agent_points_elsewhere() {
        let new = Path::new("/Applications/TalkNap.app");
        assert!(!plist_points_to(&login_agent_plist(Path::new("/Applications/KakaoAdHide.app")), new));
        assert!(plist_points_to(&login_agent_plist(new), new));
        let odd = Path::new("/Users/a/Applications/R&D <x>/TalkNap.app");
        assert!(login_agent_plist(odd).contains("R&amp;D &lt;x&gt;"));
        assert!(plist_points_to(&login_agent_plist(odd), odd));
        // a 2.7.0 test build's agent (open -a) is rewritten
        let open_agent = login_agent_plist(new).replace(
            "<string>/Applications/TalkNap.app/Contents/MacOS/TalkNap</string>",
            "<string>/usr/bin/open</string><string>-g</string><string>-a</string><string>/Applications/TalkNap.app</string><string>--args</string>");
        assert!(!plist_points_to(&open_agent, new));
    }

    #[test]
    fn old_app_only_with_old_bundle_id() {
        assert!(is_old_app(OLD_BUNDLE_ID));
        assert!(!is_old_app(BUNDLE_ID));
        assert!(!is_old_app(""));
        assert!(!is_old_app("com.kakao.KakaoTalkMac"));
    }

    #[test]
    fn accepted_pair_is_talknap() {
        assert_eq!(requirement(BUNDLE_ID, SIGNING_CERT_SHA1),
            "identifier \"io.github.pandemoniummm.TalkNap\" and certificate leaf = H\"82E7C479987E47FEAA2A457F64A8F09205F0CA77\"");
        assert_ne!(old_data_dir(), data_dir());
        assert!(data_dir().ends_with("TalkNap") && old_data_dir().ends_with("KakaoAdHide"));
        assert_ne!(launch_agent_for(OLD_BUNDLE_ID), launch_agent());
    }

    #[test]
    fn pkill_pattern_is_literal() {
        assert_eq!(regex_escape("/Applications/KakaoAdHide.app"), r"/Applications/KakaoAdHide\.app");
        assert_eq!(regex_escape("/Users/a (b)/[x]+$"), r"/Users/a \(b\)/\[x\]\+\$");
    }

    #[test]
    fn old_traces_by_name() {
        assert!(is_old_crash_report("KakaoAdHide-2026-11-25-101010.ips"));
        assert!(is_old_crash_report("KakaoAdHide_2026-11-25-101010_Mac.crash"));
        assert!(!is_old_crash_report("TalkNap-2026-11-25-101010.ips"));
        assert!(!is_old_crash_report("KakaoAdHideX-1.ips"));
        assert!(!is_old_crash_report("KakaoTalk-2026-11-25-101010.ips"));
        assert!(is_old_crash_reporter_plist("KakaoAdHide_0A1B2C.plist"));
        assert!(!is_old_crash_reporter_plist("KakaoAdHide_0A1B2C.txt"));
        assert!(!is_old_crash_reporter_plist("TalkNap_0A1B2C.plist"));
    }

    // Run by hand against disk images made by packaging/macos/build.sh --dmg:
    //   KAH_SIGNED_DMG=<signed dmg> KAH_UNSIGNED_DMG=<ad-hoc dmg> KAH_DMG_VERSION=<version> \
    //     cargo test -- --ignored disk_images
    #[test]
    #[ignore]
    fn disk_images() {
        let version = std::env::var("KAH_DMG_VERSION").unwrap();
        let check = |var: &str| {
            let work = std::env::temp_dir().join(format!("kah-dmg-{var}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&work);
            std::fs::create_dir_all(&work).unwrap();
            let r = extract_verified_app(Path::new(&std::env::var(var).unwrap()), &work, &version).map(|_| ());
            let _ = std::fs::remove_dir_all(&work);
            r
        };
        check("KAH_SIGNED_DMG").expect("signed image");
        assert!(matches!(check("KAH_UNSIGNED_DMG"), Err(VerifyError::BadPackage(ref w)) if w.contains("서명")));
        let work = std::env::temp_dir().join(format!("kah-dmg-ver-{}", std::process::id()));
        std::fs::create_dir_all(&work).unwrap();
        let r = extract_verified_app(Path::new(&std::env::var("KAH_SIGNED_DMG").unwrap()), &work, "0.0.1");
        let _ = std::fs::remove_dir_all(&work);
        assert!(matches!(r, Err(VerifyError::BadPackage(ref w)) if w.contains("버전")));
    }
}
