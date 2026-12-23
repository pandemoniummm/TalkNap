//! Windows: installed as TalkNap (2.7.0 on):
//!   - %LOCALAPPDATA%\TalkNap\TalkNap.exe, a Startup shortcut TalkNap.lnk running it with --run, an "Installed apps"
//!     entry (HKCU\...\Uninstall\TalkNap), settings in HKCU\Software\TalkNap, notifications under the
//!     AppUserModelID pandemoniummm.TalkNap,
//!   - mutex Local\TalkNap (one instance), event Local\TalkNap.Quit (asks a running copy to exit),
//!     event Local\TalkNap.Show (started again: the running copy answers on screen),
//!   - --run, --uninstall, --update, --quiet, (unchanged since 1.0.0: an old version updates by
//!     running the new exe with --quiet), --verify-feed and --verify-update (the release workflow's checks of next-*.json),
//!   - KakaoTalk's own auto start is left as the user set it.
//!
//! Setting up the ad server needs the hosts file (administrator: the exe runs itself elevated with `--hosts-add`
//! or `--hosts-remove`) and the certificate in the user's trusted roots (Windows shows a confirmation).

use crate::certs::Paths;
use crate::feed::{self, Release, VerifyError};
use crate::{hosts, setup, VERSION};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, GetCurrentProcess, GetExitCodeProcess, OpenEventW, OpenProcess, ReleaseMutex, ResetEvent,
    SetEvent, TerminateProcess, WaitForSingleObject, EVENT_MODIFY_STATE, INFINITE, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};
use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

pub const NAME: &str = "windows";
pub const APP: &str = "TalkNap";
const MUTEX: &str = r"Local\TalkNap";
const QUIT_EVENT: &str = r"Local\TalkNap.Quit";
const SHOW_EVENT: &str = r"Local\TalkNap.Show";
const ANSWERED_EVENT: &str = r"Local\TalkNap.Answered";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APP_KEY: &str = r"Software\TalkNap";
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\TalkNap";
const KAKAO_RUN_VALUE: &str = "KakaoTalk";
/// The AppUserModelID notifications are shown under; registered so they read "TalkNap" (removed on uninstall).
const NOTIFY_APP_ID: &str = "pandemoniummm.TalkNap";
/// Whether the taskbar is light (Settings → Personalization → Colors): the tray icon is drawn to match.
pub fn taskbar_is_light() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_value::<u32, _>("SystemUsesLightTheme"))
        .is_ok_and(|v| v != 0)
}

/// Calls `changed` when the taskbar turns light or dark. One registry value read every two seconds.
pub fn watch_taskbar_theme(changed: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        let mut light = taskbar_is_light();
        loop {
            std::thread::sleep(std::time::Duration::from_secs(2));
            let now = taskbar_is_light();
            if now != light {
                light = now;
                changed();
            }
        }
    });
}

/// Where an AppUserModelID's DisplayName and icon are registered.
fn app_id_key(id: &str) -> String { format!(r"Software\Classes\AppUserModelId\{id}") }

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }
fn env_dir(var: &str) -> PathBuf { PathBuf::from(std::env::var_os(var).unwrap_or_default()) }

pub fn install_dir() -> PathBuf { env_dir("LOCALAPPDATA").join(APP) }
pub fn installed_exe() -> PathBuf { install_dir().join(format!("{APP}.exe")) }
fn startup_dir() -> PathBuf { env_dir("APPDATA").join(r"Microsoft\Windows\Start Menu\Programs\Startup") }
fn startup_lnk() -> PathBuf { startup_dir().join(format!("{APP}.lnk")) }
pub fn update_temp_dir() -> PathBuf { std::env::temp_dir().join(format!("{APP}-update")) }

/// App data next to the installed exe (removed with it on uninstall).
pub fn data_dir() -> PathBuf { install_dir() }

// ---------------------------------------------------------------- settings (HKCU\Software\TalkNap)

/// For server.log: "Windows <DisplayVersion> build <CurrentBuild>.<UBR>" (ProductName says Windows 10 on Windows 11).
pub fn os_version() -> String {
    let Ok(k) = RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
    else { return "Windows".into() };
    let display: String = k.get_value("DisplayVersion").unwrap_or_default();
    let build: String = k.get_value("CurrentBuild").unwrap_or_default();
    let ubr: u32 = k.get_value("UBR").unwrap_or_default();
    format!("Windows {display} build {build}.{ubr}")
}

pub fn get(name: &str) -> Option<String> {
    let k = RegKey::predef(HKEY_CURRENT_USER).open_subkey(APP_KEY).ok()?;
    if let Ok(s) = k.get_value::<String, _>(name) { return Some(s); }
    k.get_value::<u32, _>(name).ok().map(|v| v.to_string())   // UpdateCheck is a DWORD (README documents it)
}

pub fn set(name: &str, value: Option<&str>) {
    let Ok((k, _)) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(APP_KEY) else { return };
    match value {
        None => { let _ = k.delete_value(name); }
        Some(v) if name == "UpdateCheck" => { let _ = k.set_value(name, &v.parse::<u32>().unwrap_or(1)); }
        Some(v) => { let _ = k.set_value(name, &v.to_string()); }
    }
}

// ---------------------------------------------------------------- certificate trust (CurrentUser\Root)

fn certutil(args: &[&OsStr]) -> bool {
    use std::os::windows::process::CommandExt;
    Command::new("certutil").args(args).creation_flags(0x0800_0000).stdout(std::process::Stdio::null())
        .status().map(|s| s.success()).unwrap_or(false)
}

fn thumbprint(p: &Paths) -> Option<String> { std::fs::read(&p.der).ok().map(|d| setup::sha1_hex(&d)) }

pub fn certificate_trusted(p: &Paths) -> bool {
    thumbprint(p).map(|t| certutil(&[OsStr::new("-user"), OsStr::new("-verifystore"), OsStr::new("Root"), OsStr::new(&t)])).unwrap_or(false)
}

/// Adds the certificate to the user's trusted roots. Windows asks the user to confirm.
pub fn trust_certificate(p: &Paths) -> Result<(), String> {
    if certutil(&[OsStr::new("-user"), OsStr::new("-addstore"), OsStr::new("-f"), OsStr::new("Root"), p.der.as_os_str()]) { Ok(()) }
    else { Err(text!(setup_error.certificate_not_trusted).into()) }
}

pub fn untrust_certificate(p: &Paths) {
    if let Some(t) = thumbprint(p) { let _ = certutil(&[OsStr::new("-user"), OsStr::new("-delstore"), OsStr::new("Root"), OsStr::new(&t)]); }
}

// ---------------------------------------------------------------- hosts (administrator, via an elevated copy of us)

/// Runs this exe elevated with --hosts-add / --hosts-remove (Windows shows the UAC prompt) and waits for it.
pub fn set_hosts(add: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let args = if add { "--hosts-add" } else { "--hosts-remove" };
    let (verb, file, params) = (wide("runas"), wide(&exe.display().to_string()), wide(args));
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = params.as_ptr();
    info.nShow = 0;
    if unsafe { ShellExecuteExW(&mut info) } == 0 || info.hProcess.is_null() {
        return Err(text!(setup_error.hosts_not_allowed).into());
    }
    let mut code = 1u32;
    unsafe {
        WaitForSingleObject(info.hProcess, INFINITE);
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
    }
    if code != 0 { return Err(text!(setup_error.hosts_not_written).into()); }
    Ok(())
}

/// The elevated half of set_hosts. Exit code 0 on success.
pub fn hosts_elevated(add: bool) -> i32 {
    let Ok(current) = hosts::read() else { return 1 };
    let new = if add { hosts::add(&current) } else { hosts::remove(&current) };
    if new != current && std::fs::write(hosts::HOSTS_PATH, new).is_err() { return 1; }
    use std::os::windows::process::CommandExt;
    let _ = Command::new("ipconfig").arg("/flushdns").creation_flags(0x0800_0000).stdout(std::process::Stdio::null()).status();
    0
}

// ---------------------------------------------------------------- single instance, quit event

pub struct Instance { mutex: HANDLE }
impl Drop for Instance { fn drop(&mut self) { unsafe { ReleaseMutex(self.mutex); CloseHandle(self.mutex); } } }

/// Owns Local\TalkNap for the life of the process; None when another copy runs.
pub fn single_instance() -> Option<Instance> {
    let name = wide(MUTEX);
    let m = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if m.is_null() { return None; }
    let r = unsafe { WaitForSingleObject(m, 0) };
    if r != WAIT_OBJECT_0 && r != WAIT_ABANDONED { unsafe { CloseHandle(m) }; return None; }
    let _ = std::fs::write(instance_path(), instance_id(std::process::id(), unsafe { GetCurrentProcess() }).unwrap_or_default());
    Some(Instance { mutex: m })
}

/// Who holds Local\TalkNap: "<pid> <creation time>", written when it takes it, so a copy started later can stop
/// one that hangs (started_again) and never another process that got the pid since.
fn instance_path() -> PathBuf { data_dir().join("instance") }

fn instance_id(pid: u32, process: HANDLE) -> Option<String> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::GetProcessTimes;
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
    if unsafe { GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user) } == 0 { return None; }
    Some(format!("{pid} {}", (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime)))
}

/// Started by hand while another copy holds Local\TalkNap (#18). A copy that answers (Local\TalkNap.Answered,
/// set by watch_show_event's thread) says on screen that it runs. One that doesn't is frozen: this copy offers to
/// stop it. True once it was stopped: take the lock again.
pub fn started_again() -> bool {
    let name = wide(ANSWERED_EVENT);
    let answered = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };   // auto-reset
    if answered.is_null() { signal_running(); return false; }
    unsafe { ResetEvent(answered) };
    let listened = signal_running();
    let ok = !listened || unsafe { WaitForSingleObject(answered, 3000) } == WAIT_OBJECT_0;
    unsafe { CloseHandle(answered) };
    if ok { return false; }   // it answered, or it is still starting or quitting (no Show event yet or any more)
    let Some(p) = frozen_holder() else {
        crate::ui::error(&crate::notices::not_responding_unknown());
        return false;
    };
    let stopped = crate::ui::ask(&crate::notices::not_responding()) && unsafe {
        TerminateProcess(p, 1) != 0 && WaitForSingleObject(p, 5000) == WAIT_OBJECT_0
    };
    unsafe { CloseHandle(p) };
    stopped
}

/// The process that wrote the instance file, if it is still that one (same creation time).
fn frozen_holder() -> Option<HANDLE> {
    let id = std::fs::read_to_string(instance_path()).ok()?;
    let pid: u32 = id.split(' ').next()?.parse().ok()?;
    if pid == std::process::id() { return None; }
    let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | PROCESS_SYNCHRONIZE;
    let p = unsafe { OpenProcess(access, 0, pid) };
    if p.is_null() { return None; }
    if instance_id(pid, p).as_deref() == Some(id.trim()) { Some(p) } else { unsafe { CloseHandle(p) }; None }
}

/// Makes our hidden menu window the foreground window before a menu opens on it, so the menu takes the keyboard
/// and closes when clicking elsewhere. The click came from KakaoTalk's window, and Windows only lets the
/// foreground thread hand the foreground over, so attach to its input for the call.
/// Returns the window that was in front, for `give_back_foreground`.
pub fn take_foreground(hwnd: isize) -> isize {
    use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow};
    let hwnd = hwnd as windows_sys::Win32::Foundation::HWND;
    unsafe {
        let fg = GetForegroundWindow();
        let fg_thread = if fg.is_null() { 0 } else { GetWindowThreadProcessId(fg, std::ptr::null_mut()) };
        let me = GetCurrentThreadId();
        let attached = fg_thread != 0 && fg_thread != me && AttachThreadInput(me, fg_thread, 1) != 0;
        SetForegroundWindow(hwnd);
        if attached { AttachThreadInput(me, fg_thread, 0); }
        fg as isize
    }
}

/// After the menu: if TalkNap's (hidden) window is still in front, the window that was before gets it back,
/// so KakaoTalk is active again as it was. Then the button's state follows what's in front, now and once more a
/// moment later (closing a menu by clicking another window activates that window just after).
pub fn give_back_foreground(mine: isize, prev: isize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};
    unsafe {
        if prev != 0 && GetForegroundWindow() as isize == mine { SetForegroundWindow(prev as _); }
    }
    recheck_kakao_active();
    std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_millis(300)); recheck_kakao_active(); });
}

/// Calls `on_change` (from a background thread) shortly after something in the hosts file's folder changes:
/// written, replaced or renamed (editors and security tools may swap the file rather than write it).
pub fn watch_hosts(on_change: impl Fn() + Send + 'static) {
    use windows_sys::Win32::Storage::FileSystem::{
        FindFirstChangeNotificationW, FindNextChangeNotification, FILE_NOTIFY_CHANGE_FILE_NAME,
        FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE,
    };
    let Some(dir) = Path::new(hosts::HOSTS_PATH).parent() else { return };
    let dir = wide(&dir.to_string_lossy());
    let filter = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_SIZE;
    let h = unsafe { FindFirstChangeNotificationW(dir.as_ptr(), 0, filter) };
    if h.is_null() || h == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE { return; }
    let h = h as usize;
    std::thread::spawn(move || loop {
        if unsafe { WaitForSingleObject(h as HANDLE, INFINITE) } != WAIT_OBJECT_0 { return; }
        // one change is often several notifications: let the writer finish, then look once
        std::thread::sleep(std::time::Duration::from_secs(2));
        if unsafe { FindNextChangeNotification(h as HANDLE) } == 0 { return; }
        while unsafe { WaitForSingleObject(h as HANDLE, 0) } == WAIT_OBJECT_0 {
            if unsafe { FindNextChangeNotification(h as HANDLE) } == 0 { return; }
        }
        on_change();
    });
}

/// Calls `on_change` (from a system thread) when a network interface comes, goes or changes, e.g. a VPN
/// connecting, which may put its own name resolution in front of the hosts file.
pub fn watch_network(on_change: impl Fn() + Send + Sync + 'static) {
    use windows_sys::Win32::NetworkManagement::IpHelper::{NotifyIpInterfaceChange, MIB_IPINTERFACE_ROW, MIB_NOTIFICATION_TYPE};
    use windows_sys::Win32::Networking::WinSock::AF_UNSPEC;
    type Callback = Box<dyn Fn() + Send + Sync>;
    unsafe extern "system" fn changed(ctx: *const core::ffi::c_void, _row: *const MIB_IPINTERFACE_ROW, _kind: MIB_NOTIFICATION_TYPE) {
        let f = unsafe { &*(ctx as *const Callback) };
        f();
    }
    // lives as long as the process (the notification is never cancelled)
    let ctx: &'static Callback = Box::leak(Box::new(Box::new(on_change) as Callback));
    let mut handle: HANDLE = std::ptr::null_mut();
    unsafe { NotifyIpInterfaceChange(AF_UNSPEC, Some(changed), ctx as *const Callback as *const _, false, &mut handle) };
}

/// Calls `on_quit` (from a background thread) when another copy signals Local\TalkNap.Quit.
pub fn watch_quit_event(on_quit: impl FnOnce() + Send + 'static) {
    let name = wide(QUIT_EVENT);
    let ev = unsafe { CreateEventW(std::ptr::null(), 1, 0, name.as_ptr()) };
    if ev.is_null() { return; }
    unsafe { ResetEvent(ev) };
    let ev = ev as usize;
    std::thread::spawn(move || {
        unsafe { WaitForSingleObject(ev as HANDLE, INFINITE) };
        on_quit();
    });
}

/// Calls `on_show` (from a background thread) each time another copy is started while this one runs
/// (Local\TalkNap.Show, signalled by `signal_running`).
pub fn watch_show_event(on_show: impl Fn() + Send + 'static) {
    let name = wide(SHOW_EVENT);
    let ev = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };   // auto-reset: one wake per start
    if ev.is_null() { return; }
    let ev = ev as usize;
    std::thread::spawn(move || loop {
        if unsafe { WaitForSingleObject(ev as HANDLE, INFINITE) } != WAIT_OBJECT_0 { return; }
        // tells the new copy this one runs (started_again). From this thread, not the UI's: a dialog open there
        // keeps the answer on screen waiting, and that copy must not be taken for frozen
        let answered = wide(ANSWERED_EVENT);
        let a = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, answered.as_ptr()) };
        if !a.is_null() { unsafe { SetEvent(a); CloseHandle(a); } }
        on_show();
    });
}

/// Tells the running copy that the app was started again (it answers on screen). False if none listens.
pub fn signal_running() -> bool {
    let name = wide(SHOW_EVENT);
    let ev = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr()) };
    if ev.is_null() { return false; }
    unsafe { SetEvent(ev); CloseHandle(ev); }
    true
}

/// Asks a running copy to exit and waits until it has (as 1.0.0's installer did).
pub fn stop_running() {
    let name = wide(QUIT_EVENT);
    let ev = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr()) };
    if !ev.is_null() { unsafe { SetEvent(ev); CloseHandle(ev); } }
    let mname = wide(MUTEX);
    let m = unsafe { CreateMutexW(std::ptr::null(), 0, mname.as_ptr()) };
    if m.is_null() { return; }
    let r = unsafe { WaitForSingleObject(m, 5000) };
    unsafe {
        if r == WAIT_OBJECT_0 || r == WAIT_ABANDONED { ReleaseMutex(m); }
        CloseHandle(m);
    }
}

// ---------------------------------------------------------------- install / uninstall (as 1.0.0)

pub fn self_path() -> PathBuf { std::env::current_exe().unwrap_or_default() }

pub fn is_installed_copy() -> bool {
    let a = self_path().canonicalize().ok();
    let b = installed_exe().canonicalize().ok();
    a.is_some() && a == b
}

pub fn install(quiet: bool) -> Result<(), String> {
    // Over an existing install (a newer exe run by hand, or one an update downloaded) this is an update: no
    // "installed" message, the new copy says it was updated when it starts (ui: updater::note_version).
    let existing = installed_exe().exists();
    stop_running();
    std::fs::create_dir_all(install_dir()).map_err(|e| e.to_string())?;
    // The stopped copy may take a moment to exit and release its exe: retry for 15s.
    let mut copied = std::fs::copy(self_path(), installed_exe());
    for _ in 0..30 {
        if copied.is_ok() { break; }
        std::thread::sleep(std::time::Duration::from_millis(500));
        copied = std::fs::copy(self_path(), installed_exe());
    }
    copied.map_err(|e| text!(setup_error.not_installed, why = e))?;
    let mut lnk = mslnk::ShellLink::new(installed_exe()).map_err(|e| e.to_string())?;
    lnk.set_arguments(Some("--run".into()));
    lnk.set_working_dir(Some(install_dir().display().to_string()));
    lnk.set_name(Some(APP.into()));
    lnk.create_lnk(startup_lnk()).map_err(|e| e.to_string())?;
    register_notifications();

    let (k, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(UNINSTALL_KEY).map_err(|e| e.to_string())?;
    let exe = installed_exe().display().to_string();
    let _ = k.set_value("DisplayName", &text!(windows_apps_list.name).to_string());
    let _ = k.set_value("DisplayVersion", &VERSION.to_string());
    let _ = k.set_value("Publisher", &"TalkNap".to_string());
    let _ = k.set_value("DisplayIcon", &exe);
    let _ = k.set_value("InstallLocation", &install_dir().display().to_string());
    let _ = k.set_value("UninstallString", &format!("\"{exe}\" --uninstall"));
    let _ = k.set_value("QuietUninstallString", &format!("\"{exe}\" --uninstall --quiet"));
    let _ = k.set_value("NoModify", &1u32);   // u32 is written as REG_DWORD
    let _ = k.set_value("NoRepair", &1u32);
    let size_kb = std::fs::metadata(installed_exe()).map(|m| (m.len() / 1024) as u32).unwrap_or(0);
    let _ = k.set_value("EstimatedSize", &size_kb);

    if !quiet && !existing {
        crate::ui::show(&crate::notices::installed());
    }
    Command::new(installed_exe()).current_dir(install_dir()).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// What Windows records under HKCU about the Startup shortcut `<app>.lnk`: Task Manager's on/off choice and the
/// "new startup app" notification it showed once.
fn startup_records(app: &str) -> [(&'static str, String); 2] {
    [
        (r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder", format!("{app}.lnk")),
        (r"Software\Microsoft\Windows\CurrentVersion\RunNotification", format!("StartupTNoti{app}.lnk")),
    ]
}

pub fn uninstall(quiet: bool) -> Result<(), String> {
    stop_running();
    let undo = setup::undo();
    let _ = std::fs::remove_file(startup_lnk());
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    // Windows keeps Task Manager's on/off for the shortcut apart from it: left behind, a later install would start
    // turned off.
    for (key, value) in startup_records(APP) {
        if let Ok(k) = hkcu.open_subkey_with_flags(key, winreg::enums::KEY_SET_VALUE) { let _ = k.delete_value(value); }
    }
    let _ = hkcu.delete_subkey_all(UNINSTALL_KEY);
    let _ = hkcu.delete_subkey_all(APP_KEY);
    let _ = std::fs::remove_dir_all(update_temp_dir());
    let _ = std::fs::remove_dir_all(setup::cert_dir());
    for f in ["server.log", "server.log.old", "icon.png"] { let _ = std::fs::remove_file(data_dir().join(f)); }
    if !quiet {
        match &undo {
            Ok(()) => crate::ui::show(&crate::notices::removed()),
            Err(e) => crate::ui::error(&crate::notices::uninstall_incomplete(e)),
        }
    }
    let _ = hkcu.delete_subkey_all(app_id_key(NOTIFY_APP_ID));   // after the notification above, which is shown under it
    // The exe can't delete itself while running: cmd does it after we exit (rmdir without /s only removes an
    // empty folder, so nothing else that happens to be in there is touched). Uninstalling from the tray menu runs
    // in the app itself, which can take a while to exit, so cmd keeps retrying for about a minute.
    if installed_exe().exists() {
        use std::os::windows::process::CommandExt;
        let (exe, dir) = (installed_exe(), install_dir());
        let cmd = format!(
            "/c for /l %i in (1,1,30) do @(ping 127.0.0.1 -n 3 >nul & if exist \"{e}\" (del /f /q \"{e}\" 2>nul) & if not exist \"{e}\" (rmdir \"{d}\" 2>nul & exit))",
            e = exe.display(), d = dir.display()
        );
        // Break away from a job the app may run in (one that kills its children on exit); fall back if not allowed.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
        let spawn = |flags| Command::new("cmd.exe").raw_arg(&cmd).creation_flags(flags).spawn();
        if spawn(CREATE_NO_WINDOW | CREATE_BREAKAWAY_FROM_JOB).is_err() { let _ = spawn(CREATE_NO_WINDOW); }
    }
    undo
}

// ---------------------------------------------------------------- KakaoTalk

fn find_kakao() -> Option<PathBuf> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let mut c: Vec<PathBuf> = Vec::new();
    if let Ok(run) = hkcu.open_subkey(RUN_KEY) {
        if let Some(p) = run.get_value::<String, _>(KAKAO_RUN_VALUE).ok().and_then(|v| exe_from_command_line(&v)) { c.push(p.into()); }
    }
    for base in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] { c.push(env_dir(base).join(r"Kakao\KakaoTalk\KakaoTalk.exe")); }
    c.into_iter().find(|p| !p.as_os_str().is_empty() && p.exists())
}

pub fn exe_from_command_line(cmd: &str) -> Option<String> {
    let cmd = cmd.trim();
    if let Some(rest) = cmd.strip_prefix('"') { return rest.find('"').filter(|&e| e > 0).map(|e| rest[..e].to_string()); }
    let i = cmd.to_ascii_lowercase().find(".exe")?;
    (i > 0).then(|| cmd[..i + 4].to_string())
}

// ---------------------------------------------------------------- KakaoTalk active or not (the menu button dims)

/// Follows the foreground window (a system event, nothing polled) and tells the server whether KakaoTalk is the
/// active app. Call on the UI thread: the hook's callback runs from its message loop. TalkNap's own menu
/// counts as another app: KakaoTalk dims its icons while the menu is open, so the button dims with them.
pub fn watch_kakao_active() {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, EVENT_SYSTEM_FOREGROUND, WINEVENT_OUTOFCONTEXT};
    unsafe extern "system" fn on_foreground(_: HWINEVENTHOOK, _: u32, hwnd: HWND, _: i32, _: i32, _: u32, _: u32) {
        note_foreground(hwnd);
    }
    unsafe {
        SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, std::ptr::null_mut(), Some(on_foreground), 0, 0, WINEVENT_OUTOFCONTEXT);
        note_foreground(GetForegroundWindow());
    }
}

/// Checks the foreground window again now (after TalkNap's own menu closes).
pub fn recheck_kakao_active() {
    note_foreground(unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() });
}

fn note_foreground(hwnd: windows_sys::Win32::Foundation::HWND) {
    if hwnd.is_null() { return; }
    crate::server::set_kakao_active(is_kakao_main(hwnd));
}

/// Whether `hwnd` is KakaoTalk's main window itself (class EVA_Window_Dblclk, titled "카카오톡"). Not its other
/// windows: KakaoTalk's sidebar dims while a chat room is in front, and also while the ad slot (a window of its
/// own, owned by the main one) has the focus, after a click on it.
fn is_kakao_main(hwnd: windows_sys::Win32::Foundation::HWND) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetAncestor, GetClassNameW, GetWindowTextW, GA_ROOT};
    let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
    let root = if root.is_null() { hwnd } else { root };
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(root, buf.as_mut_ptr(), buf.len() as i32) };
    if n <= 0 || String::from_utf16_lossy(&buf[..n as usize]) != "EVA_Window_Dblclk" { return false; }
    let n = unsafe { GetWindowTextW(root, buf.as_mut_ptr(), buf.len() as i32) };
    n > 0 && String::from_utf16_lossy(&buf[..n as usize]) == "카카오톡"
}

/// Whether a KakaoTalk.exe process runs.
pub fn kakao_running() -> bool { !kakao_pids().is_empty() }

/// The KakaoTalk.exe processes (a process snapshot, no external program).
fn kakao_pids() -> Vec<u32> {
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };
    let mut pids = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE { return pids; }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut e) != 0;
        while ok {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            if String::from_utf16_lossy(&e.szExeFile[..len]).eq_ignore_ascii_case("KakaoTalk.exe") { pids.push(e.th32ProcessID); }
            ok = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    pids
}

/// The menu's "restart KakaoTalk": ends it (closing its window only hides it in the tray) and starts it again once
/// it has exited, so it fetches the blank ad anew. In the background: waits up to 10 s for it to exit.
pub fn restart_kakao() {
    std::thread::spawn(|| {
        for pid in kakao_pids() {
            unsafe {
                let p = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, 0, pid);
                if p.is_null() { continue; }
                if TerminateProcess(p, 0) != 0 { WaitForSingleObject(p, 10_000); }
                CloseHandle(p);
            }
        }
        if let Some(k) = find_kakao() { let _ = Command::new(k).spawn(); }
    });
}

/// When started by hand (after installing, or from the Start menu), also starts KakaoTalk unless it already runs.
/// At sign-in KakaoTalk starts (or not) by its own setting.
pub fn start_kakao(at_sign_in: bool) {
    if at_sign_in || kakao_running() { return; }
    if let Some(k) = find_kakao() { let _ = Command::new(k).spawn(); }
}

// ---------------------------------------------------------------- notifications (toasts)

/// Registers the notification sender name (an unpackaged app's AppUserModelID needs a DisplayName to show as
/// "TalkNap" rather than an id). Cheap, so it's also done at each start (repaired settings).
pub fn register_notifications() {
    // the app icon for the notification header: a PNG next to the exe (removed on uninstall)
    let png = install_dir().join("icon.png");
    let icon_ok = std::fs::write(&png, include_bytes!("../../assets/icon-256.png")).is_ok();
    if let Ok((k, _)) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(app_id_key(NOTIFY_APP_ID)) {
        let _ = k.set_value("DisplayName", &"TalkNap".to_string());
        if icon_ok { let _ = k.set_value("IconUri", &png.display().to_string()); }
    }
}

/// Shows a Windows notification: the title, then `text` as up to two lines (split at the first newline, so a
/// sentence isn't broken mid-way). `on_click` runs (on a system thread) when it's clicked while this app runs.
/// False if it couldn't be shown (notifications off for the app still count as shown: Windows keeps them quiet).
/// `buttons`: (label, id) pairs. `on_click` gets the clicked button's id, or None for the notification itself.
pub fn notify(title: &str, text: &str, buttons: &[(&str, &str)], on_click: Option<Box<dyn Fn(Option<String>) + Send>>) -> bool {
    use tauri_winrt_notification::Toast;
    let (line1, line2) = text.split_once('\n').unwrap_or((text, ""));
    let mut t = Toast::new(NOTIFY_APP_ID).title(title).text1(line1);
    if !line2.is_empty() { t = t.text2(line2); }
    for (label, id) in buttons { t = t.add_button(label, id); }
    if let Some(f) = on_click { t = t.on_activated(move |id| { f(id); Ok(()) }); }
    t.show().is_ok()
}

pub fn open_url(url: &str) {
    use std::os::windows::process::CommandExt;
    let _ = Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).creation_flags(0x0800_0000).spawn();
}

/// Nothing to do at the first start on Windows (the install did it all).
pub fn first_run() {}
pub fn login_item_enabled() -> bool { startup_lnk().exists() }
pub fn set_login_item(_on: bool) -> Result<(), String> { Ok(()) }   // the Startup shortcut is part of the install

// ---------------------------------------------------------------- updates

pub fn can_update_in_place() -> bool { true }

/// Downloads and verifies the new exe, then runs it with --quiet: it installs itself over this copy (stopping
/// this one through the quit event) and starts. The caller quits on Ok.
pub fn install_update(r: &Release) -> Result<(), crate::updater::InstallError> {
    use crate::updater::InstallError;
    let dir = update_temp_dir();
    std::fs::create_dir_all(&dir).map_err(|e| InstallError::Io(e.to_string()))?;
    let exe = dir.join(format!("{APP}.exe"));
    crate::updater::download(r, &exe)?;
    feed::verify_release_file(r, &exe).map_err(InstallError::Verify)?;
    Command::new(&exe).arg("--quiet").current_dir(&dir).spawn().map_err(|e| InstallError::Io(e.to_string()))?;
    Ok(())
}

/// Removes the installer an update left behind (it may still be exiting: retry a little).
pub fn cleanup_update_temp() {
    std::thread::spawn(|| {
        for _ in 0..10 {
            let dir = update_temp_dir();
            if !dir.exists() || std::fs::remove_dir_all(&dir).is_ok() { return; }
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
    });
}

pub fn verify_package(r: &Release, exe: &Path) -> Result<(), VerifyError> {
    r.check_url()?;
    feed::verify_release_file(r, exe)
}

#[cfg(test)]
mod tests {
    #[test]
    fn uninstall_forgets_the_startup_choice_of_the_shortcut() {
        let [(approved, choice), (noti, shown)] = super::startup_records(super::APP);
        assert!(approved.ends_with(r"Explorer\StartupApproved\StartupFolder") && noti.ends_with("RunNotification"));
        assert_eq!((choice.as_str(), shown.as_str()), ("TalkNap.lnk", "StartupTNotiTalkNap.lnk"));
        // the value names match the Startup shortcut uninstall removes
        assert_eq!(super::startup_lnk().file_name().unwrap().to_str(), Some(choice.as_str()));
    }
}
