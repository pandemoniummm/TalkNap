// KakaoAdHide - empties the ad banner of KakaoTalk (Windows, macOS) by answering its ad requests locally.
//
//   KakaoAdHide                 Windows, first run from anywhere: install (as 1.0.0 did), then run;
//                               from the install folder, or on macOS: run (tray / menu bar)
//   KakaoAdHide --run           what the login item runs (Windows: also starts KakaoTalk to the tray)
//   KakaoAdHide --uninstall     remove everything (Windows; on macOS use the menu)
//   KakaoAdHide --update        check for an update now and install it after verifying it
//   --quiet                     no message boxes (install / uninstall)
//   KakaoAdHide --verify-feed <next-*.json> <package>     used by the release workflow (default entry = this version)
//   KakaoAdHide --verify-update <next-*.json> <package>   the same checks on the entry this version would take (this version or newer)
//   KakaoAdHide --version
//   TalkNap --swap-app <a> <b>  macOS: swaps two folders in one step; the update's swap script runs it (keep it)
#![cfg_attr(windows, windows_subsystem = "windows")]

use talknap::*;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |f: &str| args.iter().any(|a| a.eq_ignore_ascii_case(f));
    let quiet = has("--quiet");

    if has("--version") { println!("{VERSION}"); return; }
    if let Some(i) = args.iter().position(|a| a == "--verify-feed") {
        let code = match (args.get(i + 1), args.get(i + 2)) {
            (Some(f), Some(p)) => updater::verify_command(f, p),
            _ => 1,
        };
        std::process::exit(code);
    }
    if let Some(i) = args.iter().position(|a| a == "--verify-update") {
        let code = match (args.get(i + 1), args.get(i + 2)) {
            (Some(f), Some(p)) => updater::verify_update_command(f, p),
            _ => 1,
        };
        std::process::exit(code);
    }
    #[cfg(windows)]
    {
        if has("--hosts-add") { std::process::exit(platform::hosts_elevated(true, has(platform::CLEAN_OLD_ARG))); }
        if has("--hosts-remove") { std::process::exit(platform::hosts_elevated(false, false)); }
        if has("--uninstall") {
            let r = platform::uninstall(quiet);
            std::process::exit(if r.is_ok() { 0 } else { 1 });
        }
    }
    #[cfg(target_os = "macos")]
    if let Some(i) = args.iter().position(|a| a == "--swap-app") {
        let ok = match (args.get(i + 1), args.get(i + 2)) {
            (Some(a), Some(b)) => platform::swap_apps(std::path::Path::new(a), std::path::Path::new(b)).is_ok(),
            _ => false,
        };
        std::process::exit(if ok { 0 } else { 1 });
    }
    if has("--update") { std::process::exit(update_now(quiet)); }

    #[cfg(windows)]
    {
        if !has("--run") && !platform::is_installed_copy() {
            if let Err(e) = platform::install(quiet) {
                if !quiet { ui::error(&notices::failed(&e)); }
                std::process::exit(1);
            }
            return;
        }
        let _instance = match platform::single_instance() {
            Some(i) => i,
            // Started again by hand: the running copy answers (asks to set up, or says it runs), or, when it can't
            // (frozen), this one offers to stop it and runs instead. Not at sign-in.
            None if !has("--run") && platform::started_again() => {
                let Some(i) = platform::single_instance() else { return };
                i
            }
            None => return,
        };
        platform::cleanup_update_temp();
        ui::run(has("--run"));
    }
    #[cfg(target_os = "macos")]
    {
        let _ = quiet;
        if platform::offer_move_to_applications() { return; }
        platform::migrate_old();
        platform::remove_update_leftovers();
        let _lock = match platform::single_instance() {
            Some(l) => l,
            // Started again from another place or with `open -n`: the running copy answers, or, when it can't (the
            // old app, or one that hangs), this one offers to stop it and runs instead. Not at sign-in.
            None if !has("--run") && platform::started_again() => {
                let Some(l) = platform::single_instance() else { return };
                l
            }
            None => return,
        };
        ui::run(has("--run"));
    }
}

/// --update: 0 = update started, 2 = up to date, 3 = not verified, 1 = error.
fn update_now(quiet: bool) -> i32 {
    match updater::check() {
        Err(e) => { if !quiet { ui::error(&e.problem()); } 1 }
        Ok(updater::Check::UpToDate) => { if !quiet { ui::show(&notices::up_to_date()); } 2 }
        Ok(updater::Check::Available(f)) => match platform::install_update(&f) {
            Ok(()) => 0,
            Err(updater::InstallError::Verify(e)) => {
                eprintln!("update {} not verified: {e}", f.version);
                if !quiet && ui::ask(&notices::update_unverified()) { platform::open_url(&f.page_url()); }
                3
            }
            Err(e) => { if !quiet { ui::error(&notices::download_failed(&e.to_string())); } 1 }
        },
    }
}
