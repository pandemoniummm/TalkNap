//! The tray (Windows) / menu bar (macOS) app: first-time setup with consent, the local ad server, update checks.

use crate::feed::Release;
use crate::notices::{self, Ask, Notice, Problem};
use crate::setup::{self, Status};
use crate::updater::{self, Check, CheckError};
use crate::{platform, VERSION};
use std::time::Duration;
use tao::event::{Event, StartCause};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

#[cfg(target_os = "macos")]
pub fn message(title: &str, text: &str) { platform::alert(title, text, notices::OK, None); }

#[cfg(not(target_os = "macos"))]
pub fn message(title: &str, text: &str) {
    let _ = rfd::MessageDialog::new().set_level(rfd::MessageLevel::Info).set_title(title).set_description(text)
        .set_buttons(rfd::MessageButtons::Ok).show();
}

pub fn confirm(title: &str, text: &str, ok: &str, cancel: &str) -> bool { confirm_label(title, text, ok, cancel) }

/// Something to know, nothing to decide: a notification (a message box if it can't be shown, e.g. not allowed).
pub fn show(n: &Notice) {
    #[cfg(any(windows, target_os = "macos"))]
    if platform::notify(&n.title, &n.body, &[], None) { return; }
    message(&n.title, &n.body);
}

/// A question; true when the user picks `ok`.
pub fn ask(a: &Ask) -> bool { confirm_label(&a.title, &a.body, a.ok, a.cancel) }

/// Something went wrong: a message box (not a notification that could be missed).
pub fn error(p: &Problem) { message(&p.title, &p.body) }

#[cfg(target_os = "macos")]
fn confirm_label(title: &str, text: &str, ok: &str, cancel: &str) -> bool { platform::alert(title, text, ok, Some(cancel)) }

#[cfg(not(target_os = "macos"))]
fn confirm_label(title: &str, text: &str, ok: &str, cancel: &str) -> bool {
    match rfd::MessageDialog::new().set_level(rfd::MessageLevel::Info).set_title(title).set_description(text)
        .set_buttons(rfd::MessageButtons::OkCancelCustom(ok.into(), cancel.into())).show()
    {
        rfd::MessageDialogResult::Ok => true,
        rfd::MessageDialogResult::Custom(label) => label == ok,
        _ => false,
    }
}

/// "업데이트 완료", if one is waiting to be told.
fn tell_updated() {
    if let Some(from) = updater::take_updated_from() {
        crate::server::note(&format!("update notice shown (from {from})"));
        show(&notices::updated(&from));
    }
}

fn is_skipped(f: &Release) -> bool { updater::skipped().as_deref() == Some(f.version.as_str()) }

enum UserEvent {
    Menu(MenuId),
    UpdateChecked(Result<Check, CheckError>, bool),
    /// The taskbar turned light or dark: redraw the tray icon.
    #[cfg_attr(not(windows), allow(dead_code))]
    ThemeChanged,
    TimerCheck,
    RouteCheck,
    #[cfg_attr(not(windows), allow(dead_code))]
    Quit,
    /// The blank ad's logo was clicked: show the menu at the cursor.
    #[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
    ShowMenu,
    /// The "new version" notification or its Update button was clicked: install.
    #[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
    InstallUpdate,
    /// The "unblocked" notification or its Set up again button was clicked.
    #[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
    Reroute,
    /// The app was started again while this copy runs.
    #[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
    Reopened,
}

#[derive(Clone, Copy)]
enum Action { Setup, RestartKakao, Check, Update, Changes, Skip, AutoUpdate, Login, Uninstall, Quit }

struct Items {
    _status: MenuItem,
    setup: MenuItem,
    restart_kakao: MenuItem,
    update: MenuItem,
    changes: MenuItem,
    skip: MenuItem,
    check: MenuItem,
    auto_update: CheckMenuItem,
    login: CheckMenuItem,
    uninstall: MenuItem,
    quit: MenuItem,
}

struct App {
    status: Status,
    pending: Option<Release>,
    tray: Option<TrayIcon>,
    items: Option<Items>,
    proxy: EventLoopProxy<UserEvent>,
    /// A hidden window to own the menu opened from the blank ad.
    #[cfg(any(windows, target_os = "macos"))]
    menu_window: Option<tao::window::Window>,
}

impl App {
    fn status_text(&self) -> String {
        match &self.status {
            Status::Serving => notices::status::SERVING.into(),
            Status::NotSetUp => notices::status::NOT_SET_UP.into(),
            Status::PortBusy(_) => notices::status::PORT_BUSY.into(),
            Status::NotRouted => notices::status::NOT_ROUTED.into(),
            Status::Failed(e) => notices::status::failed(e),
        }
    }

    fn build_menu(&mut self) -> Menu {
        let menu = Menu::new();
        let header = MenuItem::new(format!("TalkNap {VERSION}"), false, None);
        let status = MenuItem::new(self.status_text(), false, None);
        use notices::menu as m;
        let setup = MenuItem::new(m::SETUP, self.status != Status::Serving, None);
        let restart_kakao = MenuItem::new(m::RESTART_KAKAO, true, None);
        let update = MenuItem::new(m::UPDATE, false, None);
        let changes = MenuItem::new(m::CHANGES, false, None);
        let skip = MenuItem::new(m::SKIP, false, None);
        let check = MenuItem::new(m::CHECK, true, None);
        let auto_update = CheckMenuItem::new(m::AUTO_UPDATE, true, updater::enabled(), None);
        let login = CheckMenuItem::new(m::LOGIN, cfg!(target_os = "macos"), platform::login_item_enabled(), None);
        let uninstall = MenuItem::new(m::UNINSTALL, true, None);
        let quit = MenuItem::new(m::QUIT, true, None);
        let _ = menu.append_items(&[&header, &status]);
        if self.status != Status::Serving { let _ = menu.append(&setup); }
        if cfg!(any(windows, target_os = "macos")) { let _ = menu.append(&restart_kakao); }
        let _ = menu.append(&PredefinedMenuItem::separator());
        if let Some(f) = &self.pending {
            update.set_text(m::update_to(&f.version));
            update.set_enabled(true);
            changes.set_enabled(true);
            skip.set_enabled(true);
            let _ = menu.append_items(&[&update, &changes, &skip]);
        } else {
            let _ = menu.append(&check);
        }
        let _ = menu.append(&auto_update);
        if cfg!(target_os = "macos") { let _ = menu.append(&login); }
        let _ = menu.append_items(&[&PredefinedMenuItem::separator(), &uninstall, &quit]);
        self.items = Some(Items { _status: status, setup, restart_kakao, update, changes, skip, check, auto_update, login, uninstall, quit });
        menu
    }

    fn refresh(&mut self) {
        let menu = self.build_menu();
        if let Some(t) = &self.tray {
            t.set_menu(Some(Box::new(menu)));
            let i = icon(self.pending.is_some(), self.status != Status::Serving);
            #[cfg(target_os = "macos")]
            let _ = t.set_icon_templated(Some(i));
            #[cfg(not(target_os = "macos"))]
            let _ = t.set_icon(Some(i));
            let _ = t.set_tooltip(Some(format!("TalkNap {VERSION} - {}", self.status_text())));
        }
    }

    /// Setup (with consent the first time), then the server.
    fn start(&mut self, ask: bool) {
        setup::open_log();
        let m = setup::missing();
        if m.any() {
            let agreed = platform::get("Consented").is_some();
            if !agreed && !ask { self.status = Status::NotSetUp; return; }
            if !agreed && !self::ask(&notices::first_setup(platform::login_item_enabled())) {
                crate::server::note("setup declined");
                self.status = Status::NotSetUp;
                return;
            }
            platform::set("Consented", Some("1"));
            if let Err(e) = setup::complete(&m) {
                crate::server::note(&format!("setup not finished: {e}"));
                self.status = Status::NotSetUp;
                error(&notices::setup_failed(&e));
                return;
            }
            crate::server::note("setup done");
        }
        self.status = setup::serve();
        crate::server::note(&format!("status: {:?}", self.status));
        self.port_busy();
        // KakaoTalk already running keeps its own banner until it restarts (#22). Not started yet (first install),
        // start_kakao starts it after this.
        #[cfg(any(windows, target_os = "macos"))]
        if m.any() && self.status == Status::Serving && platform::kakao_running() && self::ask(&notices::restart_kakao()) {
            crate::server::note("KakaoTalk restarted after setup");
            platform::restart_kakao();
        }
    }

    fn port_busy(&self) {
        if let Status::PortBusy(e) = &self.status {
            error(&notices::port_busy(e));
        }
    }

    fn check_updates(&self, interactive: bool) {
        let proxy = self.proxy.clone();
        std::thread::spawn(move || { let _ = proxy.send_event(UserEvent::UpdateChecked(updater::check(), interactive)); });
    }

    fn install(&mut self, f: Release) -> bool {
        if !platform::can_update_in_place() {
            if ask(&notices::update_not_possible()) { platform::open_url(&f.page_url()); }
            return false;
        }
        crate::server::note(&format!("update {}: downloading", f.version));
        match platform::install_update(&f) {
            Ok(()) => { crate::server::note(&format!("update {}: verified, handing over", f.version)); true }
            Err(updater::InstallError::Verify(e)) => {
                crate::server::note(&format!("update {} not verified: {e}", f.version));
                if ask(&notices::update_unverified()) { platform::open_url(&f.page_url()); }
                false
            }
            Err(e) => {
                crate::server::note(&format!("update {} failed: {e}", f.version));
                error(&notices::download_failed(&e.to_string()));
                false
            }
        }
    }

    fn offer(&mut self, f: Release) -> bool {
        if ask(&notices::offer_update(&f.version)) { return self.install(f); }
        false
    }
}

// ---------------------------------------------------------------- event handlers (true: exit)

impl App {
    /// First event: setup and server, KakaoTalk (when started by hand), the tray icon, the blank ad's menu.
    fn init(&mut self, at_sign_in: bool, target: &EventLoopWindowTarget<UserEvent>) {
        platform::first_run();
        #[cfg(any(windows, target_os = "macos"))]
        platform::register_notifications();
        let previous = updater::note_version();
        let just_updated = previous.is_some();
        let updated_from = updater::hold_updated_from(previous);
        self.start(true);
        #[cfg(any(windows, target_os = "macos"))]
        platform::start_kakao(at_sign_in);
        #[cfg(not(any(windows, target_os = "macos")))]
        let _ = at_sign_in;
        #[cfg(not(any(windows, target_os = "macos")))]
        let _ = target;
        let menu = self.build_menu();
        let i = icon(false, self.status != Status::Serving);
        let builder = TrayIconBuilder::new().with_menu(Box::new(menu)).with_tooltip(format!("TalkNap {VERSION}"));
        #[cfg(target_os = "macos")]
        let builder = builder.with_icon_templated(i);
        #[cfg(not(target_os = "macos"))]
        let builder = builder.with_icon(i);
        self.tray = builder.build().ok();
        self.refresh();
        // Right after an update the next version is looked for at once, and "업데이트 완료" waits for the answer: going
        // on to a newer one (through a `via` version), only the last copy tells it (#80).
        let check_first = updated_from.as_ref().filter(|_| updater::holds_notice_at_start(just_updated, updater::enabled()));
        if let Some(from) = check_first {
            crate::server::note(&format!("update notice held (from {from})"));
        } else {
            tell_updated();
        }
        #[cfg(any(windows, target_os = "macos"))]
        {
            // the menu opened from the blank ad's button
            self.menu_window = tao::window::WindowBuilder::new().with_visible(false).with_title("TalkNap").build(target).ok();
            if self.menu_window.is_some() {
                let p = self.proxy.clone();
                crate::server::set_menu_handler(menu_token(), move || { let _ = p.send_event(UserEvent::ShowMenu); });
            }
            platform::watch_kakao_active();
        }
        if check_first.is_some() { self.check_updates(false); }
    }

    /// The blank ad's button was clicked: the tray's menu at the cursor.
    #[cfg(windows)]
    fn show_menu(&mut self) {
        use tao::platform::windows::WindowExtWindows;
        use tray_icon::menu::ContextMenu;
        let Some(hwnd) = self.menu_window.as_ref().map(WindowExtWindows::hwnd) else { return };
        // the same menu as the tray's (one menu, so its items match what the event handler expects)
        let menu = self.build_menu();
        if let Some(t) = &self.tray { t.set_menu(Some(Box::new(menu.clone()))); }
        // KakaoTalk dims its icons while the menu is open: the button too (not left to the foreground event, which
        // a hidden window doesn't reliably get), then whatever is in front once it closes
        crate::server::set_kakao_active(false);
        let prev = platform::take_foreground(hwnd);
        unsafe { menu.show_context_menu_for_hwnd(hwnd, None); }
        platform::give_back_foreground(hwnd, prev);
    }

    /// The blank ad's button was clicked: the menu bar menu at the cursor.
    #[cfg(target_os = "macos")]
    fn show_menu(&mut self) {
        use tao::platform::macos::WindowExtMacOS;
        use tray_icon::menu::ContextMenu;
        let Some(view) = self.menu_window.as_ref().map(WindowExtMacOS::ns_view) else { return };
        let menu = self.build_menu();
        if let Some(t) = &self.tray { t.set_menu(Some(Box::new(menu.clone()))); }
        // SAFETY: the view belongs to menu_window, which lives as long as the app; None = at the mouse pointer
        unsafe { menu.show_context_menu_for_nsview(view as *const _, None); }
    }

    fn route_check(&mut self) {
        let next = match &self.status {
            Status::Serving if !setup::routed() => Some(Status::NotRouted),
            Status::NotRouted if setup::routed() => Some(Status::Serving),
            _ => None,
        };
        if let Some(n) = next {
            let unrouted = n == Status::NotRouted;
            crate::server::note(if unrouted { "route check: ad hosts no longer come here" } else { "route check: ad hosts come here again" });
            self.status = n;
            self.refresh();
            if unrouted { self.tell_unrouted(); }
        }
    }

    /// The hosts file lost our lines while running (#11): the menu alone says so, which nobody sees. A
    /// notification with Set up again / Later; where none can be shown, the same question in a dialog.
    fn tell_unrouted(&mut self) {
        let n = notices::unrouted();
        #[cfg(any(windows, target_os = "macos"))]
        {
            let p = self.proxy.clone();
            let shown = platform::notify(&n.title, &n.body, notices::SET_UP_AGAIN_BUTTONS,
                Some(Box::new(move |id| {
                    if id.as_deref() != Some("later") { let _ = p.send_event(UserEvent::Reroute); }
                })));
            if shown { return; }
        }
        if confirm(&n.title, &n.body, notices::SET_UP_AGAIN, notices::LATER) { self.reroute(); }
    }

    /// Puts the hosts lines back (asks for administrator rights) when they're still missing.
    fn reroute(&mut self) {
        if self.status != Status::NotRouted { return; }
        if let Err(e) = platform::set_hosts(true) { error(&notices::setup_failed(&e)); }
        self.status = if setup::routed() { Status::Serving } else { Status::NotRouted };
        self.refresh();
    }

    fn update_checked(&mut self, result: Result<Check, CheckError>, interactive: bool) -> bool {
        crate::server::note(&match &result {
            Ok(Check::Available(f)) => format!("update check: {} available", f.version),
            Ok(Check::UpToDate) => "update check: up to date".into(),
            Err(e) => format!("update check failed: {e:?}"),
        });
        // a held "업데이트 완료" is told now, unless this check goes on to a newer version by itself
        let newer = match &result { Ok(Check::Available(f)) => Some(f), _ => None };
        let goes_on = updater::installs_unasked(newer.is_some(), interactive, newer.is_some_and(is_skipped), platform::can_update_in_place());
        if !goes_on { tell_updated(); }
        match result {
            Ok(Check::Available(f)) => {
                if !interactive && is_skipped(&f) { return false; }
                // automatic update (#37): found by the daily check (only made while it's on), installed without
                // asking; the new copy says "업데이트 완료". If installing fails, say so and ask.
                let mut install_failed = false;
                if goes_on {
                    crate::server::note(&format!("update {}: installing automatically", f.version));
                    match platform::install_update(&f) {
                        Ok(()) => { crate::server::note(&format!("update {}: verified, handing over", f.version)); return true; }
                        Err(e) => {
                            crate::server::note(&format!("update {} failed: {e}", f.version));
                            tell_updated();
                            install_failed = true;
                        }
                    }
                }
                self.pending = Some(f.clone());
                self.refresh();
                let (notified, failed) = (updater::notified(), updater::failure_notified());
                if updater::tells(interactive, install_failed, &f.version, notified.as_deref(), failed.as_deref()) {
                    updater::set_notified(&f.version);
                    if install_failed { updater::set_failure_notified(&f.version); }
                    // a notification with Update / Later (found by the daily check or from the menu); the
                    // notification itself or Update installs, no further question
                    let n = notices::found(&f.version, install_failed);
                    #[cfg(any(windows, target_os = "macos"))]
                    {
                        let p = self.proxy.clone();
                        let shown = platform::notify(&n.title, &n.body, notices::UPDATE_BUTTONS,
                            Some(Box::new(move |id| {
                                if id.as_deref() != Some("later") { let _ = p.send_event(UserEvent::InstallUpdate); }
                            })));
                        if shown { return false; }
                    }
                    // no notifications: the same words in a box
                    if install_failed { return confirm(&n.title, &n.body, notices::UPDATE, notices::LATER) && self.install(f); }
                    return self.offer(f);
                }
            }
            Ok(Check::UpToDate) => {
                self.pending = None;
                self.refresh();
                if interactive { show(&notices::up_to_date()); }
            }
            Err(e) => if interactive { error(&e.problem()) },
        }
        false
    }

    fn action(&self, id: &MenuId) -> Option<Action> {
        let items = self.items.as_ref()?;
        [
            (items.setup.id(), Action::Setup), (items.restart_kakao.id(), Action::RestartKakao), (items.check.id(), Action::Check), (items.update.id(), Action::Update),
            (items.changes.id(), Action::Changes), (items.skip.id(), Action::Skip), (items.auto_update.id(), Action::AutoUpdate),
            (items.login.id(), Action::Login), (items.uninstall.id(), Action::Uninstall), (items.quit.id(), Action::Quit),
        ].into_iter().find(|(i, _)| *i == id).map(|(_, a)| a)
    }

    /// Started again while running: if the slot isn't emptied yet (setup declined), ask again as the menu's setup
    /// item does; otherwise say it already runs, so a second start never looks like nothing happened.
    fn reopened(&mut self) {
        if self.status == Status::NotSetUp {
            platform::set("Consented", None);
            self.start(true);
            self.refresh();
        } else {
            // Opened again because the ads came back (#23): offer Set up again, not "already running"
            let was_unrouted = self.status == Status::NotRouted;
            self.route_check();
            if self.status != Status::NotRouted {
                show(&notices::already_running());
            } else if was_unrouted {
                self.tell_unrouted(); // route_check told already when it just found the lines gone
            }
        }
    }

    fn menu(&mut self, id: &MenuId) -> bool {
        match self.action(id) {
            Some(Action::Setup) => {
                if self.status == Status::NotRouted { self.reroute(); } else {
                    platform::set("Consented", None);
                    self.start(true);
                    self.refresh();
                }
            }
            Some(Action::RestartKakao) => {
                #[cfg(any(windows, target_os = "macos"))]
                platform::restart_kakao();
            }
            Some(Action::Check) => self.check_updates(true),
            Some(Action::Update) => if let Some(f) = self.pending.clone() { return self.install(f) },
            Some(Action::Changes) => if let Some(f) = &self.pending { platform::open_url(&f.page_url()) },
            Some(Action::Skip) => {
                if let Some(f) = self.pending.take() { updater::skip(&f.version); }
                self.refresh();
            }
            Some(Action::AutoUpdate) => { updater::set_enabled(!updater::enabled()); self.refresh(); }
            Some(Action::Login) => {
                let on = !platform::login_item_enabled();
                match platform::set_login_item(on) {
                    Err(e) => error(&notices::login_item_failed(&e)),
                    // macOS tells about the new login item in its own words; this says what it is (#32)
                    #[cfg(target_os = "macos")]
                    Ok(()) if on => show(&notices::login_item_on()),
                    Ok(()) => {}
                }
                self.refresh();
            }
            Some(Action::Uninstall) => {
                if !ask(&notices::uninstall()) { return false; }
                // Windows says how it went itself (the same uninstall runs from Settings > Apps)
                let result = platform::uninstall(false);
                if cfg!(target_os = "macos") {
                    match result {
                        Ok(()) => show(&notices::removed()),
                        Err(e) => error(&notices::uninstall_incomplete(&e)),
                    }
                }
                return true;
            }
            Some(Action::Quit) => return true,
            None => {}
        }
        false
    }
}

/// Background timers: update checks a minute after start and then daily; every 10 minutes whether the ad hosts are
/// still sent here (hosts file edited, resolver cache).
fn start_timers(proxy: &EventLoopProxy<UserEvent>) {
    let p = proxy.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(60));
        loop {
            let _ = p.send_event(UserEvent::TimerCheck);
            std::thread::sleep(Duration::from_secs(24 * 60 * 60));
        }
    });
    // Whether the ad hosts still come to this computer: right after something that may have changed it, plus
    // every 10 minutes as a safety net (a resolver that ignores the hosts file, a watch that stopped).
    // Kicks that come together (one edit is several file events; a network change, several interface events)
    // make one check.
    // Each kick names its reason; the event-driven ones go in server.log (not the 10-minute one: noise).
    let (kick, kicks) = std::sync::mpsc::channel::<&'static str>();
    let p = proxy.clone();
    std::thread::spawn(move || {
        while let Ok(first) = kicks.recv() {
            std::thread::sleep(Duration::from_secs(3));
            let mut reasons = vec![first];
            while let Ok(r) = kicks.try_recv() { reasons.push(r); }
            if let Some(line) = route_check_line(&reasons) { crate::server::note(&line); }
            let _ = p.send_event(UserEvent::RouteCheck);
        }
    });
    #[cfg(any(windows, target_os = "macos"))]
    {
        let k = kick.clone();
        platform::watch_hosts(move || { let _ = k.send(KICK_HOSTS); });
        let k = std::sync::Mutex::new(kick.clone());
        platform::watch_network(move || { if let Ok(k) = k.lock() { let _ = k.send(KICK_NETWORK); } });
    }
    // Waking from sleep: the wall clock jumps past what a 30 s sleep should take.
    let k = kick.clone();
    std::thread::spawn(move || loop {
        let before = std::time::SystemTime::now();
        std::thread::sleep(Duration::from_secs(30));
        if before.elapsed().is_ok_and(|d| d > Duration::from_secs(90)) { let _ = k.send(KICK_WOKE); }
    });
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(10 * 60));
        let _ = kick.send(KICK_TIMER);
    });
}

#[cfg(not(target_os = "macos"))]
#[cfg_attr(not(windows), allow(dead_code))]
const KICK_HOSTS: &str = "hosts folder changed";
/// macOS watches the hosts file itself, not its folder.
#[cfg(target_os = "macos")]
const KICK_HOSTS: &str = "hosts file changed";
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
const KICK_NETWORK: &str = "network changed";
const KICK_WOKE: &str = "woke from sleep";
const KICK_TIMER: &str = "10-minute check";

/// The server.log line for one route check: its reasons, each once, in the order they came; none when the
/// 10-minute check was the only reason.
fn route_check_line(reasons: &[&str]) -> Option<String> {
    let mut seen: Vec<&str> = Vec::new();
    for r in reasons { if *r != KICK_TIMER && !seen.contains(r) { seen.push(r); } }
    (!seen.is_empty()).then(|| format!("route check: {}", seen.join(", ")))
}

pub fn run(at_sign_in: bool) -> ! {
    setup::open_log();
    crate::server::log_panics();
    crate::server::note(&crate::server::start_line(VERSION, &platform::os_version(), at_sign_in));
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    #[cfg(target_os = "macos")]
    let mut event_loop = event_loop;
    #[cfg(target_os = "macos")]
    {
        use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
        event_loop.set_activation_policy(ActivationPolicy::Accessory);
    }
    let proxy = event_loop.create_proxy();
    {
        let p = proxy.clone();
        MenuEvent::set_event_handler(Some(move |e: MenuEvent| { let _ = p.send_event(UserEvent::Menu(e.id)); }));
    }
    #[cfg(windows)]
    {
        let p = proxy.clone();
        platform::watch_quit_event(move || { let _ = p.send_event(UserEvent::Quit); std::thread::sleep(Duration::from_secs(3)); std::process::exit(0); });
    }
    #[cfg(any(windows, target_os = "macos"))]
    {
        let p = proxy.clone();
        platform::watch_show_event(move || { let _ = p.send_event(UserEvent::Reopened); });
    }
    #[cfg(windows)]
    {
        let p = proxy.clone();
        platform::watch_taskbar_theme(move || { let _ = p.send_event(UserEvent::ThemeChanged); });
    }
    start_timers(&proxy);

    let mut app = App {
        status: Status::NotSetUp, pending: None, tray: None, items: None, proxy,
        #[cfg(any(windows, target_os = "macos"))]
        menu_window: None,
    };

    // Once leaving, nothing more is handled: events that queued up meanwhile still arrive before the loop ends. An
    // uninstall takes our hosts lines out, and its own route check would offer to put them back (#96).
    let mut leaving = false;
    event_loop.run(move |event, target, control_flow| {
        *control_flow = ControlFlow::Wait;
        leaving = leaving || match event {
            Event::NewEvents(StartCause::Init) => { app.init(at_sign_in, target); false }
            #[cfg(any(windows, target_os = "macos"))]
            Event::UserEvent(UserEvent::ShowMenu) => { app.show_menu(); false }
            Event::UserEvent(UserEvent::ThemeChanged) => { app.refresh(); false }
            #[cfg(any(windows, target_os = "macos"))]
            Event::UserEvent(UserEvent::InstallUpdate) => app.pending.clone().is_some_and(|f| app.install(f)),
            #[cfg(any(windows, target_os = "macos"))]
            Event::UserEvent(UserEvent::Reroute) => { app.reroute(); false }
            Event::UserEvent(UserEvent::Reopened) => { app.reopened(); false }
            // TalkNap.app opened again from Finder, Launchpad or Spotlight (no second process on macOS)
            #[cfg(target_os = "macos")]
            Event::Reopen { .. } => {
                // clicking one of our notifications brings the app forward with a reopen too: not started again
                if !platform::reopen_from_notification() { app.reopened(); }
                false
            }
            Event::UserEvent(UserEvent::Quit) => true,
            Event::UserEvent(UserEvent::RouteCheck) => { app.route_check(); false }
            Event::UserEvent(UserEvent::TimerCheck) => { if updater::enabled() { app.check_updates(false); } false }
            Event::UserEvent(UserEvent::UpdateChecked(result, interactive)) => app.update_checked(result, interactive),
            Event::UserEvent(UserEvent::Menu(id)) => app.menu(&id),
            _ => false,
        };
        if leaving { *control_flow = ControlFlow::Exit; }
    })
}

/// The token for the blank ad's menu button (see server::MENU_PATH). Made once and kept in the settings, so the
/// blank ad KakaoTalk already holds (it asks again only every hour) keeps working after TalkNap restarts or
/// updates.
#[cfg(any(windows, target_os = "macos"))]
fn menu_token() -> String {
    // A token kept from 2.1.0-2.2.0 (hash based) stays: replacing it would break the button in the blank ad
    // KakaoTalk already holds until its next request (up to a day). It only guards popping the menu up.
    if let Some(t) = platform::get("MenuToken").filter(|t| t.len() == 32 && t.bytes().all(|b| b.is_ascii_hexdigit())) {
        return t;
    }
    let t = random_token();
    platform::set("MenuToken", Some(&t));
    t
}

/// 32 hex characters from the system's secure random source.
#[cfg(any(windows, target_os = "macos"))]
fn random_token() -> String {
    use ring::rand::SecureRandom;
    let mut b = [0u8; 16];
    if ring::rand::SystemRandom::new().fill(&mut b).is_err() {
        // practically never; still unguessable enough for what the token guards (popping the menu up)
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        b = (nanos ^ (u128::from(std::process::id()) << 64)).to_le_bytes();
    }
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The tray (Windows) / menu bar (macOS) icon, drawn here (no image files): the app's tag mark in one colour
/// (assets/icon-line.svg). Windows: white on a dark taskbar, near black on a light one, scaled down from this one
/// 32 px image; macOS: a template (black, tinted by the system). Outlined while not working; a dot when an update
/// is waiting.
fn icon(update: bool, inactive: bool) -> Icon {
    #[cfg(windows)]
    let light = platform::taskbar_is_light();
    #[cfg(not(windows))]
    let light = false;
    // clear rows above and below the drawn image up to ICON_HEIGHT (none on Windows)
    let mut rgba = vec![0; ICON_SIZE * (ICON_HEIGHT - ICON_SIZE) / 2 * 4];
    rgba.extend(icon_rgba(update, inactive, light));
    rgba.resize(ICON_SIZE * ICON_HEIGHT * 4, 0);
    Icon::from_rgba(rgba, ICON_SIZE as u32, ICON_HEIGHT as u32).expect("icon")
}

const ICON_SIZE: usize = 32;
/// macOS shows the image 22 pt tall (tray-icon), so the 32 px tag sits on a 44 px (22 pt at 2x) canvas and is
/// 16 pt tall, like the icons beside it.
const ICON_HEIGHT: usize = if cfg!(target_os = "macos") { 44 } else { ICON_SIZE };
/// The outline's width while not working, in image px. macOS shows them 1:1 on a 2x screen: 3 px, like the outline
/// icons beside it in the menu bar.
const EDGE: f32 = if cfg!(target_os = "macos") { 3.0 } else { 2.0 };

fn icon_rgba(update: bool, inactive: bool, light: bool) -> Vec<u8> {
    const S: usize = ICON_SIZE;
    let (mark, dot): ([u8; 3], [u8; 3]) = if cfg!(target_os = "macos") {
        ([0; 3], [0; 3])
    } else if light {
        ([0x1b; 3], [0xe2, 0x4e, 0x38])
    } else {
        ([0xff; 3], [0xff, 0x6a, 0x55])
    };
    // the tag: 5×8 units of 4 px, corners of 1 unit, a hole of 2 units centred 2 units from the top. Signed
    // distance to its rounded rectangle:
    let tag = |x: f32, y: f32| {
        let (hw, hh, r) = (10.0f32, 16.0f32, 4.0f32);
        let (qx, qy) = ((x - 16.0).abs() - hw + r, (y - 16.0).abs() - hh + r);
        qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
    };
    let mut px = vec![0u8; S * S * 4];
    for y in 0..S {
        for x in 0..S {
            // coverage of the tag and of the dot, 4x4 supersampled for smooth edges
            let (mut body, mut badge) = (0f32, 0f32);
            for sy in 0..4 {
                for sx in 0..4 {
                    let (fx, fy) = (x as f32 + (sx as f32 + 0.5) / 4.0, y as f32 + (sy as f32 + 0.5) / 4.0);
                    let (d, hole) = (tag(fx, fy), (fx - 16.0).hypot(fy - 8.0) <= 4.0);
                    // the update dot, top right, with a clear ring cut out of the tag around it
                    let from_dot = (fx - 27.2).hypot(fy - 4.8);
                    if update && from_dot <= 7.6 {
                        if from_dot <= 4.8 { badge += 1.0 / 16.0; }
                        continue;
                    }
                    // filled with the hole cut out; while not working, the edge only and the hole filled
                    if if inactive { (-EDGE..=0.0).contains(&d) || hole } else { d <= 0.0 && !hole } { body += 1.0 / 16.0; }
                }
            }
            let all = body + badge;
            if all > 0.0 {
                let i = (y * S + x) * 4;
                for c in 0..3 {
                    px[i + c] = ((f32::from(mark[c]) * body + f32::from(dot[c]) * badge) / all).round() as u8;
                }
                px[i + 3] = (all.min(1.0) * 255.0) as u8;
            }
        }
    }
    px
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_check_lines() {
        assert_eq!(route_check_line(&[KICK_TIMER]), None);
        #[cfg(not(target_os = "macos"))]
        let hosts = "route check: hosts folder changed";
        #[cfg(target_os = "macos")]
        let hosts = "route check: hosts file changed";
        assert_eq!(route_check_line(&[KICK_HOSTS, KICK_HOSTS, KICK_TIMER]).as_deref(), Some(hosts));
        assert_eq!(route_check_line(&[KICK_NETWORK, KICK_WOKE, KICK_NETWORK]).as_deref(), Some("route check: network changed, woke from sleep"));
    }

    /// Writes the tray icon states to target/tray-*.rgba (32x32 RGBA) to look at: `cargo test tray_preview -- --ignored`
    #[test]
    #[ignore]
    fn tray_preview() {
        for (name, update, inactive) in [("on", false, false), ("off", false, true), ("update", true, false)] {
            for (theme, light) in [("dark", false), ("light", true)] {
                std::fs::write(format!("target/tray-{name}-{theme}.rgba"), super::icon_rgba(update, inactive, light)).unwrap();
            }
        }
    }
}
