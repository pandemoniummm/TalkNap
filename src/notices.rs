//! Everything the app says to the user, in one place for both platforms: notifications, questions and errors,
//! the menu labels and the status line. The rest of the code picks one of these and shows it with `ui::show`,
//! `ui::ask` or `ui::error`; how it's shown (a Windows notification, a message box) is up to the platform.
//!
//! Style: short titles ("업데이트 완료", "광고 칸 비우기 실패"), bodies of at most two lines, everyday words rather than
//! technical ones. Error details (why a file didn't verify, which program holds port 443) come from where the
//! error happened and are put on the second line.

use crate::VERSION;

/// Something to know, nothing to decide: a notification where the platform has them.
pub struct Notice { pub title: String, pub body: String }

/// A question with two buttons; `ok` is the one that does something.
pub struct Ask { pub title: String, pub body: String, pub ok: &'static str, pub cancel: &'static str }

/// Something went wrong and the user should know (a message box, not a notification that could be missed).
pub struct Problem { pub title: String, pub body: String }

fn notice(title: &str, body: String) -> Notice { Notice { title: title.into(), body } }
fn problem(title: &str, body: String) -> Problem { Problem { title: title.into(), body } }

// ---------------------------------------------------------------- notifications

pub fn updated(previous: &str) -> Notice { notice("업데이트 완료", format!("TalkNap {VERSION}\n이전 버전 {previous}")) }
/// Shown with the buttons below; the notification itself or `UPDATE` installs, `LATER` closes it.
pub fn new_version(version: &str) -> Notice { notice("새 버전", format!("TalkNap {version}\n지금 업데이트할까요?")) }
pub const UPDATE: &str = "업데이트";
pub const LATER: &str = "나중에";
/// The ad addresses no longer come to this computer (another program or an antivirus put the hosts file back).
/// Shown with `SET_UP_AGAIN` / `LATER`; the notification itself or `SET_UP_AGAIN` sets the hosts file up again.
pub fn unrouted() -> Notice { notice("광고 차단이 풀렸습니다", "hosts 파일이 바뀌어 광고가 다시 보일 수 있습니다\n누르면 다시 비웁니다(관리자 권한 필요)".into()) }
pub const SET_UP_AGAIN: &str = "다시 비우기";
/// The buttons of `new_version` and of `unrouted`: (label, id).
pub const UPDATE_BUTTONS: &[(&str, &str)] = &[(UPDATE, "update"), (LATER, "later")];
pub const SET_UP_AGAIN_BUTTONS: &[(&str, &str)] = &[(SET_UP_AGAIN, "setup"), (LATER, "later")];
/// Every set of notification buttons. macOS shows only the sets registered at start (#31): a notification with
/// another set comes without buttons.
pub const BUTTON_SETS: &[&[(&str, &str)]] = &[UPDATE_BUTTONS, SET_UP_AGAIN_BUTTONS];
pub fn up_to_date() -> Notice { notice("최신 버전", format!("TalkNap {VERSION}")) }
pub fn installed() -> Notice { notice("설치 완료", "로그인하면 함께 켜집니다\n메뉴: 카카오톡 빈 칸 왼쪽 버튼".into()) }
/// Started again while running (set up): the running copy says so instead of nothing happening.
pub fn already_running() -> Notice { notice("이미 켜져 있습니다", "메뉴: 카카오톡 빈 칸 왼쪽 버튼".into()) }
pub fn removed() -> Notice { notice("제거 완료", "TalkNap을 지웠습니다".into()) }
/// The move to the new names was declined or failed while the old certificate and hosts block still work.
pub fn moving_postponed() -> Notice { notice("이름 바꾸기를 미뤘습니다", "광고 칸은 그대로 비어 있습니다.\n다음에 켤 때 다시 묻습니다.".into()) }

// ---------------------------------------------------------------- questions

/// The consent question before the first setup. `login_item`: macOS has just added the login item (first_run), and
/// shows its own "background activity" notification for it at about the same time.
pub fn first_setup(login_item: bool) -> Ask {
    #[cfg(not(target_os = "macos"))]
    let body = {
        let _ = login_item;
        // Short lines: a message box wraps long ones in the middle of a word.
        "카카오톡 광고 칸을 비우려면 처음 한 번 준비가 필요합니다.\n\n\
• 이 컴퓨터 전용 인증서를 등록합니다.\n   카카오톡 광고 주소 두 곳에만 쓰입니다.\n   serv.ds.kakao.com, display.ad.daum.net\n\
• hosts 파일에 두 줄을 넣습니다(관리자 권한 필요).\n\n\
광고 서버에는 접속하지 않고, 광고 대신 빈 칸이 보입니다.\n\
다음 등 일부 사이트의 광고도 함께 안 보일 수 있습니다.\n\
제거하면 모두 원래대로 돌아갑니다."
            .to_string()
    };
    // The macOS alert drops leading spaces and wraps short lines at its narrow width (in the middle of
    // "display.ad.daum.net"); a long body gets the wide alert. So: long sentences, one address per line (#32).
    #[cfg(target_os = "macos")]
    let body = format!(
        "카카오톡 광고 칸을 비우려면 처음 한 번 준비가 필요합니다.\n\n\
• 이 컴퓨터 전용 인증서를 등록합니다. 카카오톡 광고 주소 두 곳에만 쓰입니다.\n\
serv.ds.kakao.com\ndisplay.ad.daum.net\n\
• hosts 파일에 두 줄을 넣습니다(관리자 권한 필요).\n{}\n\
광고 서버에는 접속하지 않고, 광고 대신 빈 칸이 보입니다. 다음 등 일부 사이트의 광고도 함께 안 보일 수 있습니다. \
제거하면 모두 원래대로 돌아갑니다.",
        if login_item { format!("• {LOGIN_ITEM_NOTE}\n") } else { String::new() }
    );
    Ask { title: "광고 칸 비우기".into(), body, ok: "시작", cancel: "나중에" }
}

/// macOS: what the system's one-time "background activity" notification is about (it can't be reworded, and on
/// its own looks like something running in secret).
#[cfg(target_os = "macos")]
const LOGIN_ITEM_NOTE: &str =
    "로그인할 때 TalkNap이 켜지도록 로그인 항목을 넣었습니다. macOS가 이 항목에 대해 백그라운드 활동 알림을 한 번 띄웁니다. 메뉴의 \"로그인할 때 실행\"에서 끌 수 있습니다.";

/// macOS: "로그인할 때 실행" was turned on from the menu. macOS shows its background activity notification only the
/// first time (turned off and on again it didn't), so this says what it was about rather than that it comes.
#[cfg(target_os = "macos")]
pub fn login_item_on() -> Notice {
    notice("로그인할 때 실행", "로그인하면 TalkNap이 함께 켜집니다\nmacOS의 백그라운드 활동 알림이 이 항목입니다".into())
}

/// An install from before the rename (KakaoAdHide): its certificate and hosts block are redone under the new name.
pub fn moving() -> Ask {
    #[cfg(not(target_os = "macos"))]
    let body = "KakaoAdHide가 TalkNap으로 이름을 바꿨습니다.\n\
인증서와 hosts 파일을 새 이름으로 옮깁니다(확인 창 두세 번).";
    #[cfg(target_os = "macos")]
    let body = "KakaoAdHide가 TalkNap으로 이름을 바꿨습니다.\n\
인증서와 hosts 파일을 새 이름으로 바꾸고 옛 것을 지웁니다. 확인 창이 두세 번 뜨고, 알림 허용도 다시 묻습니다.";
    Ask { title: "이름 바꾸기".into(), body: body.into(), ok: "계속", cancel: LATER }
}

pub fn offer_update(version: &str) -> Ask {
    Ask { title: format!("새 버전 {version}"), body: "지금 업데이트할까요?".into(), ok: UPDATE, cancel: LATER }
}

pub fn uninstall() -> Ask {
    Ask {
        title: "제거".into(),
        body: "TalkNap을 제거할까요?\n이 앱이 바꾼 것을 모두 원래대로 돌려놓습니다. 카카오톡은 그대로입니다.".into(),
        ok: "제거",
        cancel: "취소",
    }
}

/// The downloaded update didn't verify; `ok` opens the release page.
pub fn update_unverified() -> Ask {
    Ask {
        title: "업데이트 중단".into(),
        body: "받은 파일이 정식 파일인지 확인하지 못했습니다.\n릴리스 페이지에서 직접 받아 주세요.".into(),
        ok: "릴리스 페이지 열기",
        cancel: "닫기",
    }
}

/// macOS: the app can't replace itself; `ok` opens the release page.
pub fn update_not_possible() -> Ask {
    Ask {
        title: "업데이트 불가".into(),
        body: "응용 프로그램 폴더 밖이거나 권한이 없습니다.\n릴리스 페이지에서 직접 받아 주세요.".into(),
        ok: "릴리스 페이지 열기",
        cancel: "닫기",
    }
}

/// macOS: started from outside the Applications folder; `place` is where it runs ("디스크 이미지(TalkNap 2.7.1)",
/// "다운로드 폴더"), empty when unknown.
pub fn move_to_applications(place: &str) -> Ask {
    let here = if place.is_empty() { "응용 프로그램 폴더 밖에서 실행 중입니다.".to_string() } else { format!("지금 {place}에서 실행 중입니다.") };
    Ask {
        title: "응용 프로그램 폴더로 옮기기".into(),
        body: format!("{here}\n응용 프로그램 폴더로 옮겨야 로그인할 때 켜지고 업데이트됩니다."),
        ok: "옮기기",
        cancel: "그대로 실행",
    }
}

/// macOS: started while another copy holds the lock and doesn't answer (the old KakaoAdHide, or a TalkNap that hangs
/// or is older): `name` with its particle ("KakaoAdHide가"), `app` where it runs. `ok` stops it and starts this one.
pub fn other_copy_running(name: &str, app: &str) -> Ask {
    Ask {
        title: "다른 곳에서 실행 중".into(),
        body: format!("{name} 켜져 있어 이 앱을 켤 수 없습니다.\n{app}"),
        ok: "끄고 이 앱 켜기",
        cancel: "닫기",
    }
}

/// Windows: started while the running copy holds the lock and doesn't answer (frozen). `ok` stops it and starts
/// this one.
pub fn not_responding() -> Ask {
    Ask {
        title: "TalkNap이 응답하지 않음".into(),
        body: "켜져 있는 TalkNap이 응답하지 않습니다.\n끄고 다시 켤까요?".into(),
        ok: "끄고 다시 켜기",
        cancel: "닫기",
    }
}

// ---------------------------------------------------------------- problems

pub fn check_failed(why: &str) -> Problem { problem("업데이트 확인 실패", why.into()) }
/// The update information couldn't be fetched (not: fetched and not valid, which `check_failed` says).
pub fn check_failed_offline(why: &str) -> Problem { problem("업데이트 확인 실패", format!("인터넷 연결을 확인해 주세요.
{why}")) }
pub fn download_failed(why: &str) -> Problem { problem("업데이트 실패", format!("인터넷 연결을 확인해 주세요.\n{why}")) }
pub fn setup_failed(why: &str) -> Problem { problem("광고 칸 비우기 실패", why.into()) }
pub fn port_busy(who: &str) -> Problem { problem("443 포트 사용 중", format!("다른 프로그램이 443 포트를 쓰고 있습니다.\n{who}")) }
/// macOS: as `other_copy_running`, but where it runs is unknown (not an app bundle).
pub fn other_copy_unknown(name: &str) -> Problem { problem("다른 곳에서 실행 중", format!("{name} 켜져 있어 이 앱을 켤 수 없습니다.\n그 앱을 끄고 다시 실행해 주세요.")) }
/// Windows: as `not_responding`, but which process it is isn't known.
pub fn not_responding_unknown() -> Problem { problem("TalkNap이 응답하지 않음", "작업 관리자에서 TalkNap을 끝내고\n다시 실행해 주세요.".into()) }
pub fn failed(why: &str) -> Problem { problem("오류", why.into()) }
pub fn uninstall_incomplete(left: &str) -> Problem { problem("제거 중 오류", format!("일부를 정리하지 못했습니다.\n{left}")) }
pub fn move_failed(folder: &str) -> Problem { problem("옮기기 실패", format!("{folder}에 직접 끌어다 놓아 주세요.")) }
pub fn login_item_failed(why: &str) -> Problem { problem("로그인 항목 변경 실패", why.into()) }

// ---------------------------------------------------------------- menu and status

pub mod menu {
    pub const SETUP: &str = "광고 칸 비우기 시작…";
    pub const UPDATE: &str = "업데이트";
    pub const CHANGES: &str = "변경 내역 보기";
    pub const SKIP: &str = "이 버전 건너뛰기";
    pub const CHECK: &str = "업데이트 확인";
    pub const AUTO_CHECK: &str = "업데이트 자동 확인";
    pub const LOGIN: &str = "로그인할 때 실행";
    pub const RESTART_KAKAO: &str = "카카오톡 다시 시작";
    pub const UNINSTALL: &str = "TalkNap 제거…";
    pub const QUIT: &str = "종료";
    pub fn update_to(version: &str) -> String { format!("{version}(으)로 업데이트") }
}

pub mod status {
    pub const SERVING: &str = "광고 칸을 비우는 중";
    pub const NOT_SET_UP: &str = "아직 광고 칸을 비우지 않습니다";
    pub const PORT_BUSY: &str = "443 포트를 다른 프로그램이 쓰고 있습니다";
    pub const NOT_ROUTED: &str = "광고 주소가 이 컴퓨터로 오지 않습니다";
    pub fn failed(why: &str) -> String { format!("오류: {why}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(s: &str) -> usize { s.lines().count() }

    #[test]
    fn notifications_are_short() {
        for n in [unrouted(), moving_postponed()] { assert!(lines(&n.body) <= 2, "{}", n.body); }
        for n in [updated("1.0.0"), new_version("9.9.9"), up_to_date(), installed(), removed(), already_running()] {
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
        for a in [offer_update("9.9.9"), uninstall(), update_unverified(), update_not_possible(), move_to_applications(""),
                  move_to_applications("디스크 이미지(TalkNap 2.7.1)")] {
            assert!(a.title.chars().count() <= 16 && lines(&a.body) <= 2, "{}", a.title);
        }
        assert!(lines(&moving().body) <= 2);
        for p in [check_failed("x"), check_failed_offline("x"), download_failed("x"), setup_failed("x"), port_busy("x"), failed("x"),
                  uninstall_incomplete("x"), move_failed("x"), login_item_failed("x")] {
            assert!(p.title.chars().count() <= 12 && lines(&p.body) <= 2, "{}", p.title);
        }
    }

    #[test]
    fn offline_check_says_so_first() {
        let p = check_failed_offline("Connection refused");
        assert_eq!(p.body, "인터넷 연결을 확인해 주세요.
Connection refused");
    }

    #[test]
    fn moving_texts() {
        let a = moving();
        assert_eq!((a.title.as_str(), a.ok, a.cancel), ("이름 바꾸기", "계속", "나중에"));
        #[cfg(not(target_os = "macos"))]
        assert_eq!(a.body, "KakaoAdHide가 TalkNap으로 이름을 바꿨습니다.\n인증서와 hosts 파일을 새 이름으로 옮깁니다(확인 창 두세 번).");
        #[cfg(target_os = "macos")]
        assert_eq!(a.body, "KakaoAdHide가 TalkNap으로 이름을 바꿨습니다.\n인증서와 hosts 파일을 새 이름으로 바꾸고 옛 것을 지웁니다. 확인 창이 두세 번 뜨고, 알림 허용도 다시 묻습니다.");
        let n = moving_postponed();
        assert_eq!((n.title.as_str(), n.body.as_str()), ("이름 바꾸기를 미뤘습니다", "광고 칸은 그대로 비어 있습니다.\n다음에 켤 때 다시 묻습니다."));
    }
}
