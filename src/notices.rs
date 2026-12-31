//! Everything the app says to the user: notifications, questions and errors, the menu labels and the status line.
//! The wording itself is in src/text.toml (by id, `text!`); here is what each one needs filled in. The rest of the
//! code picks one of these and shows it with `ui::show`, `ui::ask` or `ui::error`; how it's shown (a Windows
//! notification, a message box) is up to the platform.
//!
//! Style: short titles ("업데이트 완료", "광고 칸 비우기 실패"), bodies of at most two lines, everyday words rather than
//! technical ones. Error details (why a file didn't verify, which program holds port 443) come from where the
//! error happened and are put on the second line.

use crate::VERSION;
use crate::feed::VerifyError;
use std::fmt;

/// Something to know, nothing to decide: a notification where the platform has them.
pub struct Notice { pub title: String, pub body: String }

/// A question with two buttons; `ok` is the one that does something.
pub struct Ask { pub title: String, pub body: String, pub ok: &'static str, pub cancel: &'static str }

/// Something went wrong and the user should know (a message box, not a notification that could be missed).
pub struct Problem { pub title: String, pub body: String }

fn notice(title: &str, body: impl Into<String>) -> Notice { Notice { title: title.into(), body: body.into() } }
fn problem(title: &str, body: impl Into<String>) -> Problem { Problem { title: title.into(), body: body.into() } }
fn question(title: impl Into<String>, body: impl Into<String>, ok: &'static str, cancel: &'static str) -> Ask {
    Ask { title: title.into(), body: body.into(), ok, cancel }
}

// ---------------------------------------------------------------- notifications

pub fn updated(previous: &str) -> Notice { notice(text!(updated.title), text!(updated.body, version = VERSION, previous = previous)) }
/// Shown with the buttons below; the notification itself or `UPDATE` installs, `LATER` closes it.
pub fn new_version(version: &str) -> Notice { notice(text!(new_version.title), text!(new_version.body, version = version)) }
/// What a found version is told with (`UPDATE_BUTTONS`): news, or that installing it without asking failed.
pub fn found(version: &str, install_failed: bool) -> Notice {
    if !install_failed { return new_version(version); }
    notice(text!(auto_update_failed.title), text!(auto_update_failed.body, version = version))
}
pub const UPDATE: &str = text!(button.update);
pub const LATER: &str = text!(button.later);
/// The only button of a message box (macOS; Windows names it itself).
#[cfg(target_os = "macos")]
pub const OK: &str = text!(button.ok);
/// The ad addresses no longer come to this computer (another program or an antivirus put the hosts file back).
/// Shown with `SET_UP_AGAIN` / `LATER`; the notification itself or `SET_UP_AGAIN` sets the hosts file up again.
pub fn unrouted() -> Notice { notice(text!(unrouted.title), text!(unrouted.body)) }
pub const SET_UP_AGAIN: &str = text!(button.set_up_again);
/// The buttons of `found` and of `unrouted`: (label, id).
pub const UPDATE_BUTTONS: &[(&str, &str)] = &[(UPDATE, "update"), (LATER, "later")];
pub const SET_UP_AGAIN_BUTTONS: &[(&str, &str)] = &[(SET_UP_AGAIN, "setup"), (LATER, "later")];
/// Every set of notification buttons. macOS shows only the sets registered at start (#31): a notification with
/// another set comes without buttons.
pub const BUTTON_SETS: &[&[(&str, &str)]] = &[UPDATE_BUTTONS, SET_UP_AGAIN_BUTTONS];
pub fn up_to_date() -> Notice { notice(text!(up_to_date.title), text!(up_to_date.body, version = VERSION)) }
pub fn installed() -> Notice { notice(text!(installed.title), text!(installed.body)) }
/// Started again while running (set up): the running copy says so instead of nothing happening.
pub fn already_running() -> Notice { notice(text!(already_running.title), text!(already_running.body)) }
pub fn removed() -> Notice { notice(text!(removed.title), text!(removed.body)) }

// ---------------------------------------------------------------- questions

/// The consent question before the first setup. `login_item`: macOS has just added the login item (first_run), and
/// shows its own "background activity" notification for it at about the same time.
pub fn first_setup(login_item: bool) -> Ask {
    // Short lines: a message box wraps long ones in the middle of a word.
    #[cfg(not(target_os = "macos"))]
    let body = {
        let _ = login_item;
        text!(first_setup.body)
    };
    // The macOS alert drops leading spaces and wraps short lines at its narrow width (in the middle of
    // "display.ad.daum.net"); a long body gets the wide alert. So: long sentences, one address per line (#32).
    #[cfg(target_os = "macos")]
    let body = text!(first_setup.body, login_item = if login_item { format!("• {LOGIN_ITEM_NOTE}\n") } else { String::new() });
    question(text!(first_setup.title), body, text!(first_setup.ok), text!(first_setup.cancel))
}

/// macOS: what the system's one-time "background activity" notification is about (it can't be reworded, and on
/// its own looks like something running in secret).
#[cfg(target_os = "macos")]
const LOGIN_ITEM_NOTE: &str = text!(first_setup.login_item_note);

/// macOS: "로그인할 때 실행" was turned on from the menu. macOS shows its background activity notification only the
/// first time (turned off and on again it didn't), so this says what it was about rather than that it comes.
#[cfg(target_os = "macos")]
pub fn login_item_on() -> Notice { notice(text!(login_item_on.title), text!(login_item_on.body)) }

pub fn offer_update(version: &str) -> Ask {
    question(text!(offer_update.title, version = version), text!(offer_update.body), UPDATE, LATER)
}

/// Setup has just finished while KakaoTalk runs: it keeps showing its own banner until it restarts. `ok` restarts
/// it as the menu's "restart KakaoTalk" does (never without asking: it can cut a call or a message being written).
pub fn restart_kakao() -> Ask {
    question(text!(restart_kakao.title), text!(restart_kakao.body), text!(restart_kakao.ok), LATER)
}

pub fn uninstall() -> Ask {
    question(text!(uninstall.title), text!(uninstall.body), text!(uninstall.ok), text!(uninstall.cancel))
}

/// The downloaded update didn't verify; `ok` opens the release page.
pub fn update_unverified() -> Ask {
    question(text!(update_unverified.title), text!(update_unverified.body), text!(update_unverified.ok), text!(update_unverified.cancel))
}

/// macOS: the app can't replace itself; `ok` opens the release page.
pub fn update_not_possible() -> Ask {
    question(text!(update_not_possible.title), text!(update_not_possible.body), text!(update_not_possible.ok), text!(update_not_possible.cancel))
}

/// macOS: started from outside the Applications folder; `place` is where it runs ("디스크 이미지(TalkNap 2.7.1)",
/// "다운로드 폴더"), empty when unknown.
pub fn move_to_applications(place: &str) -> Ask {
    let here = if place.is_empty() { text!(move_to_applications.here_unknown).to_string() } else { text!(move_to_applications.here, place = place) };
    question(text!(move_to_applications.title), text!(move_to_applications.body, here = here),
             text!(move_to_applications.ok), text!(move_to_applications.cancel))
}

/// macOS: started while another copy holds the lock and doesn't answer (it hangs): `app` is where it runs. `ok`
/// stops it and starts this one.
pub fn other_copy_running(app: &str) -> Ask {
    question(text!(other_copy_running.title), text!(other_copy_running.body, app = app), text!(other_copy_running.ok), text!(other_copy_running.cancel))
}

/// Windows: started while the running copy holds the lock and doesn't answer (frozen). `ok` stops it and starts
/// this one.
pub fn not_responding() -> Ask {
    question(text!(not_responding.title), text!(not_responding.body), text!(not_responding.ok), text!(not_responding.cancel))
}

// ---------------------------------------------------------------- problems

pub fn check_failed(why: &str) -> Problem { problem(text!(check_failed.title), text!(check_failed.body, why = why)) }
/// The update information couldn't be fetched (not: fetched and not valid, which `check_failed` says).
pub fn check_failed_offline(why: &str) -> Problem { problem(text!(check_failed_offline.title), text!(check_failed_offline.body, why = why)) }
pub fn download_failed(why: &str) -> Problem { problem(text!(download_failed.title), text!(download_failed.body, why = why)) }
pub fn setup_failed(why: &str) -> Problem { problem(text!(setup_failed.title), text!(setup_failed.body, why = why)) }
pub fn port_busy(who: &str) -> Problem { problem(text!(port_busy.title), text!(port_busy.body, who = who)) }
/// macOS: as `other_copy_running`, but where it runs is unknown (not an app bundle).
pub fn other_copy_unknown() -> Problem { problem(text!(other_copy_unknown.title), text!(other_copy_unknown.body)) }
/// Windows: as `not_responding`, but which process it is isn't known.
pub fn not_responding_unknown() -> Problem { problem(text!(not_responding_unknown.title), text!(not_responding_unknown.body)) }
pub fn failed(why: &str) -> Problem { problem(text!(failed.title), text!(failed.body, why = why)) }
pub fn uninstall_incomplete(left: &str) -> Problem { problem(text!(uninstall_incomplete.title), text!(uninstall_incomplete.body, left = left)) }
pub fn move_failed(folder: &str) -> Problem { problem(text!(move_failed.title), text!(move_failed.body, folder = folder)) }
pub fn login_item_failed(why: &str) -> Problem { problem(text!(login_item_failed.title), text!(login_item_failed.body, why = why)) }

/// Here rather than in feed.rs, which tools/feed-sign builds too, without the app's wording.
impl fmt::Display for VerifyError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            VerifyError::BadFeed => text!(update_error.bad_feed),
            VerifyError::OutsideRepository => text!(update_error.outside_repository),
            VerifyError::TooLarge => text!(update_error.too_large),
            VerifyError::SizeMismatch => text!(update_error.size_mismatch),
            VerifyError::HashMismatch => text!(update_error.hash_mismatch),
            VerifyError::BadSignature => text!(update_error.bad_signature),
            VerifyError::BadPackage(why) => return f.write_str(&text!(update_error.bad_package, why = why)),
        })
    }
}

// ---------------------------------------------------------------- menu and status

pub mod menu {
    pub const SETUP: &str = text!(menu.setup);
    pub const UPDATE: &str = text!(menu.update);
    pub const CHANGES: &str = text!(menu.changes);
    pub const SKIP: &str = text!(menu.skip);
    pub const CHECK: &str = text!(menu.check);
    pub const AUTO_UPDATE: &str = text!(menu.auto_update);
    pub const LOGIN: &str = text!(menu.login);
    pub const RESTART_KAKAO: &str = text!(menu.restart_kakao);
    pub const UNINSTALL: &str = text!(menu.uninstall);
    pub const QUIT: &str = text!(menu.quit);
    pub fn update_to(version: &str) -> String { text!(menu.update_to, version = version) }
}

pub mod status {
    pub const SERVING: &str = text!(status.serving);
    pub const NOT_SET_UP: &str = text!(status.not_set_up);
    pub const PORT_BUSY: &str = text!(status.port_busy);
    pub const NOT_ROUTED: &str = text!(status.not_routed);
    pub fn failed(why: &str) -> String { text!(status.failed, why = why) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(s: &str) -> usize { s.lines().count() }

    #[test]
    fn notifications_are_short() {
        assert!(lines(&unrouted().body) <= 2);
        for n in [updated("1.0.0"), new_version("9.9.9"), found("9.9.9", true), up_to_date(), installed(), removed(), already_running()] {
            assert!(n.title.chars().count() <= 10, "{}", n.title);
            assert!(lines(&n.body) <= 2, "{}", n.body);
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn login_item_on_is_short() {
        let n = login_item_on();
        assert!(n.title.chars().count() <= 10 && lines(&n.body) <= 2);
        assert!(first_setup(true).body.contains(LOGIN_ITEM_NOTE) && !first_setup(false).body.contains(LOGIN_ITEM_NOTE));
    }

    #[test]
    fn questions_and_problems_are_short() {
        for a in [offer_update("9.9.9"), restart_kakao(), uninstall(), update_unverified(), update_not_possible(), move_to_applications(""),
                  move_to_applications("디스크 이미지(TalkNap 2.7.1)")] {
            assert!(a.title.chars().count() <= 16 && lines(&a.body) <= 2, "{}", a.title);
        }
        for p in [check_failed("x"), check_failed_offline("x"), download_failed("x"), setup_failed("x"), port_busy("x"), failed("x"),
                  uninstall_incomplete("x"), move_failed("x"), login_item_failed("x")] {
            assert!(p.title.chars().count() <= 12 && lines(&p.body) <= 2, "{}", p.title);
        }
    }

    #[test]
    fn a_failed_automatic_install_says_so() {
        assert_eq!(found("9.9.9", true).title, text!(auto_update_failed.title));
        assert_eq!(found("9.9.9", false).title, text!(new_version.title));
        assert!(found("9.9.9", true).body.contains("9.9.9"));
    }

    #[test]
    fn offline_check_gives_the_reason_too() {
        let (offline, other) = (check_failed_offline("Connection refused").body, check_failed("Connection refused").body);
        assert!(offline.contains("Connection refused") && offline != other);
    }

    /// Wording no code uses would only mislead whoever edits src/text.toml.
    #[test]
    fn all_wording_is_used() {
        fn sources(dir: &std::path::Path, out: &mut String) {
            for f in std::fs::read_dir(dir).unwrap() {
                let f = f.unwrap().path();
                if f.is_dir() { sources(&f, out) } else if f.extension().is_some_and(|e| e == "rs") { *out += &std::fs::read_to_string(&f).unwrap(); }
            }
        }
        let mut code = String::new();
        sources(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut code);
        for id in crate::TEXT_IDS {
            assert!(code.contains(&format!("text!({id})")) || code.contains(&format!("text!({id},")), "src/text.toml: {id} is not used");
        }
    }
}
