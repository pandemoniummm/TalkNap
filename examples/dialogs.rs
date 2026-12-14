//! Shows every question and error box the app can show, one after another, with the same code the app uses.
//! For checking wording and buttons on screen; it installs and changes nothing.
//!   cargo run --example dialogs            all of them
//!   cargo run --example dialogs -- <word>  only those whose title contains <word>
//! Each answer is printed (true = the first button).

use talknap::{notices, ui};

fn main() {
    let only = std::env::args().nth(1);
    let pick = |title: &str| only.as_deref().is_none_or(|w| title.contains(w));

    let asks = [
        notices::first_setup(true), notices::first_setup(false), notices::moving(), notices::offer_update("9.9.9"), notices::uninstall(),
        notices::update_unverified(), notices::update_not_possible(), notices::move_to_applications("디스크 이미지(TalkNap 2.7.1)"),
    ];
    for a in asks.iter().filter(|a| pick(&a.title)) {
        println!("{} [{} / {}] -> {}", a.title, a.ok, a.cancel, ui::ask(a));
    }

    let problems = [
        notices::check_failed("(이유)"), notices::check_failed_offline("(이유)"), notices::download_failed("(이유)"),
        notices::setup_failed("(이유)"), notices::port_busy("(프로그램)"), notices::failed("(이유)"),
        notices::uninstall_incomplete("(남은 것)"), notices::move_failed("(폴더)"), notices::login_item_failed("(이유)"),
    ];
    for p in problems.iter().filter(|p| pick(&p.title)) {
        ui::error(p);
        println!("{} (error box) closed", p.title);
    }
}
