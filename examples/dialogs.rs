//! Shows every question and error box the app can show, one after another, with the same code the app uses.
//! For checking wording and buttons on screen; it installs and changes nothing.
//!   cargo run --example dialogs                 all of them
//!   cargo run --example dialogs -- <word>       only those whose title contains <word>
//!   cargo run --example dialogs -- --shots <dir>  each box in its own process, captured to <dir> and closed (CI, #61)
//! Each answer is printed (true = the first button).

use std::path::Path;
use std::process::Command;
use std::time::Duration;
use talknap::notices::{self, Ask, Problem};
use talknap::ui;

enum Dialog {
    Ask(Ask),
    Problem(Problem),
}

impl Dialog {
    fn title(&self) -> &str {
        match self { Dialog::Ask(a) => &a.title, Dialog::Problem(p) => &p.title }
    }
    fn show(&self) {
        match self {
            Dialog::Ask(a) => println!("{} [{} / {}] -> {}", a.title, a.ok, a.cancel, ui::ask(a)),
            Dialog::Problem(p) => { ui::error(p); println!("{} (error box) closed", p.title); }
        }
    }
}

fn dialogs() -> Vec<Dialog> {
    let asks = [
        notices::first_setup(true), notices::first_setup(false), notices::offer_update("9.9.9"), notices::restart_kakao(), notices::uninstall(),
        notices::update_unverified(), notices::update_not_possible(), notices::move_to_applications("디스크 이미지(TalkNap 2.7.1)"),
    ];
    let problems = [
        notices::check_failed("(이유)"), notices::check_failed_offline("(이유)"), notices::download_failed("(이유)"),
        notices::setup_failed("(이유)"), notices::port_busy("(프로그램)"), notices::failed("(이유)"),
        notices::uninstall_incomplete("(남은 것)"), notices::move_failed("(폴더)"), notices::login_item_failed("(이유)"),
    ];
    #[allow(unused_mut)]
    let mut all: Vec<Dialog> = asks.into_iter().map(Dialog::Ask).chain(problems.into_iter().map(Dialog::Problem)).collect();
    #[cfg(target_os = "macos")]
    all.extend([Dialog::Ask(notices::icon_cache_before_update()), Dialog::Problem(notices::icon_cache_blocks_update())]);
    all
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let all = dialogs();
    match args.first().map(String::as_str) {
        Some("--one") => {
            let n: usize = args.get(1).and_then(|n| n.parse().ok()).expect("--one <number>");
            all[n].show();
        }
        Some("--shots") => {
            let dir = Path::new(args.get(1).expect("--shots <dir>"));
            std::fs::create_dir_all(dir).expect("create the shots folder");
            for (n, d) in all.iter().enumerate() {
                let file = dir.join(format!("{n:02}-{}.png", file_name(d.title())));
                match shoot(n, &file) {
                    Ok(()) => println!("{}", file.display()),
                    Err(e) => { eprintln!("{}: {e}", d.title()); std::process::exit(1); }
                }
            }
        }
        only => {
            for d in all.iter().filter(|d| only.is_none_or(|w| d.title().contains(w))) { d.show(); }
        }
    }
}

/// Opens box `n` in a child process, captures it and closes it.
fn shoot(n: usize, file: &Path) -> Result<(), String> {
    // macOS: UserNotificationCenter, killed after the previous box, is started again by launchd at most every 10
    // seconds; sooner, the next box doesn't show (2 s apart, only every 4th or 5th was on screen).
    #[cfg(target_os = "macos")]
    if n > 0 { std::thread::sleep(Duration::from_secs(10)); }
    let mut child = Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
        .args(["--one", &n.to_string()]).spawn().map_err(|e| e.to_string())?;
    std::thread::sleep(Duration::from_secs(2));
    let shot = capture(child.id(), file);
    let _ = child.kill();
    let _ = child.wait();
    // Outside an app bundle rfd's alert can belong to UserNotificationCenter and outlive the child.
    #[cfg(target_os = "macos")]
    let _ = Command::new("/usr/bin/killall").arg("UserNotificationCenter").status();
    shot
}

/// Windows: the child's dialog window only.
#[cfg(windows)]
fn capture(pid: u32, file: &Path) -> Result<(), String> {
    let script = format!(r#"
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class W {{
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  public struct R {{ public int L, T, Rt, B; }}
}}
'@
[W]::SetProcessDPIAware() | Out-Null
$h = [IntPtr]::Zero
for ($i = 0; $i -lt 20 -and $h -eq [IntPtr]::Zero; $i++) {{ $h = (Get-Process -Id {pid}).MainWindowHandle; if ($h -eq [IntPtr]::Zero) {{ Start-Sleep -Milliseconds 250 }} }}
if ($h -eq [IntPtr]::Zero) {{ throw 'no window' }}
$r = New-Object W+R
[W]::GetWindowRect($h, [ref]$r) | Out-Null
$b = New-Object System.Drawing.Bitmap ($r.Rt - $r.L), ($r.B - $r.T)
[System.Drawing.Graphics]::FromImage($b).CopyFromScreen($r.L, $r.T, 0, 0, $b.Size)
$b.Save('{}')
"#, file.display().to_string().replace('\'', "''"));
    run(Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &script]))
}

/// macOS: the whole screen (the alert may belong to another process).
#[cfg(target_os = "macos")]
fn capture(_pid: u32, file: &Path) -> Result<(), String> {
    run(Command::new("/usr/sbin/screencapture").arg("-x").arg(file))
}

#[cfg(not(any(windows, target_os = "macos")))]
fn capture(_pid: u32, _file: &Path) -> Result<(), String> { Err("not supported here".into()) }

#[cfg(any(windows, target_os = "macos"))]
fn run(c: &mut Command) -> Result<(), String> {
    let out = c.output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
}

/// A title as a file name: letters and digits kept, the rest as '-'.
fn file_name(title: &str) -> String {
    title.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect()
}
