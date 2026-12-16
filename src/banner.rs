//! What the local ad server answers in place of KakaoTalk's ad.
//!
//! KakaoTalk asks GET /sdk/banner on serv.ds.kakao.com for a JSON list of ads and shows the first one's HTML in a
//! web view at the bottom of its main window. An empty list makes it fall back to a built-in banner, so instead
//! this returns one "ad" whose HTML is just KakaoTalk's own background: the sidebar colour for the sidebar's
//! width, the list colour for the rest. KakaoTalk draws it inside its window, so it moves and resizes with the
//! window like any other part of it. No tracking events, and the real ad servers are never contacted.

/// KakaoTalk's sidebar width and background greys. macOS: measured on KakaoTalk for Mac 26.10, dark and light
/// (light: #f5f5f5 here shows as the sidebar's on-screen #f7f7f7 after the web view's color conversion). Windows: measured on KakaoTalk 26.10 for Windows (light;
/// dark uses the macOS greys until measured).
///
/// The sidebar part is sized by the page itself (SIZE_SIDEBAR) as a fraction of the ad slot's height:
/// SIDEBAR_PER_SLOT = sidebar width / slot height, both as KakaoTalk draws them. They scale together, so this holds
/// whatever the monitor scale or KakaoTalk's own zoom; the web view's CSS pixels don't (on Windows with mixed
/// monitor scales its devicePixelRatio was 1.25 on one monitor and 1.875 on another). SIDEBAR_WIDTH is only the
/// fallback before the script runs, in CSS pixels at the default size.
/// Windows: sidebar 122 px, slot 188 px tall (measured at 150%). macOS: 78 pt over a 100 pt slot (measured on Retina, default size).
#[cfg(target_os = "macos")]
pub const SIDEBAR_PER_SLOT: (u32, u32) = (78, 100);
#[cfg(not(target_os = "macos"))]
pub const SIDEBAR_PER_SLOT: (u32, u32) = (122, 188);
#[cfg(target_os = "macos")]
pub const SIDEBAR_WIDTH: u32 = 78;
#[cfg(not(target_os = "macos"))]
pub const SIDEBAR_WIDTH: u32 = 65;
pub const DARK_SIDEBAR: &str = "#2d2d2d";
pub const DARK_LIST: &str = "#222222";
#[cfg(target_os = "macos")]
pub const LIGHT_SIDEBAR: &str = "#f5f5f5";
#[cfg(not(target_os = "macos"))]
pub const LIGHT_SIDEBAR: &str = "#ededed";
pub const LIGHT_LIST: &str = "#ffffff";

/// The menu button's grey in light mode, like KakaoTalk's sidebar icons (macOS: measured, KakaoTalk 26.10).
#[cfg(target_os = "macos")]
const ACTIVE_LIGHT: &str = "#595959";
#[cfg(not(target_os = "macos"))]
const ACTIVE_LIGHT: &str = "#6f6f6f";
/// The menu button's grey while KakaoTalk isn't the active app (its sidebar icons dim then), light and dark.
pub const INACTIVE_LIGHT: &str = "#aeaeae";   // KakaoTalk for Windows, measured; macOS #ababab, close enough
/// KakaoTalk repaints its icons a moment after it becomes active (Windows: about 24 ms after the click, the
/// button about 10 ms without waiting, measured on 360 Hz and 60 Hz screens): the button waits the difference, so
/// both land in the same frame even at 60 Hz. Dimming needs no wait.
#[cfg(target_os = "macos")]
const ACTIVE_DELAY_MS: u32 = 0;
#[cfg(not(target_os = "macos"))]
const ACTIVE_DELAY_MS: u32 = 14;
pub const INACTIVE_DARK: &str = "#707070";   // macOS dark, measured (KakaoTalk 26.10)

/// The menu button's size over the slot height, like SIDEBAR_PER_SLOT (Windows: KakaoTalk's bottom sidebar icons are
/// 21 to 23 px tall in a 125 px slot at 100%, and the tag with its line fills 16 + STROKE of 24 units, so the box is
/// 30 px there; macOS: KakaoTalk's are 18 pt tall in the 100 pt slot, KakaoTalk for Mac 26.10,
/// and the tag fills 17.4 of its box's 24 units, so the box is 25 pt).
#[cfg(target_os = "macos")]
pub const ICON_PER_SLOT: (u32, u32) = (25, 100);
#[cfg(not(target_os = "macos"))]
pub const ICON_PER_SLOT: (u32, u32) = (45, 188);

/// On hover the button gets a round highlight like KakaoTalk's own sidebar icons (KakaoTalk for Mac 26.10: a
/// 36 pt circle, the same size as theirs with ICON_PER_SLOT 25/100): padding on each side as a fraction of the
/// icon size.
#[cfg(target_os = "macos")]
const HOVER_PAD: f64 = 0.22;
#[cfg(not(target_os = "macos"))]
const HOVER_PAD: f64 = 0.18;   // Windows: a circle of 61 px per 188 px slot, as KakaoTalk's (measured at 100%)
/// WebKit repaints the button (an <svg>) on hover short of its outermost points, so the circle came out flat at the
/// sides (seen with a 25 pt icon box): an invisible shadow widens what it repaints.
#[cfg(target_os = "macos")]
const HOVER_REPAINT: &str = "box-shadow:0 0 0 1px transparent;";
#[cfg(not(target_os = "macos"))]
const HOVER_REPAINT: &str = "";
/// The highlight's darkening in light mode (KakaoTalk for Windows: #ededed to #e6e6e6).
#[cfg(target_os = "macos")]
const HOVER_LIGHT: f64 = 0.06;
#[cfg(not(target_os = "macos"))]
const HOVER_LIGHT: f64 = 0.03;

/// The button: the app's tag mark (assets/icon-line.svg) in outline, with a filled dot for the hole, like
/// KakaoTalk's own line icons beside it. The button only shows while TalkNap works, so the outline does not read
/// as the tray's "not working".
const MARK: &str = r#"<rect x="7.375" y="4" width="9.25" height="16" rx="1.25"/><circle cx="12" cy="8.5" r="1.75" fill="currentColor" stroke="none"/>"#;
#[cfg(target_os = "macos")]
const STROKE: f64 = 1.37;   // 1.43 pt: KakaoTalk's icon lines, 2.8 to 2.9 px measured on a 2x screen
#[cfg(not(target_os = "macos"))]
const STROKE: f64 = 1.6;   // Windows: 2 px in the 30 px box at 100% (3 px at 150%), as KakaoTalk's icon lines

/// The blank ad. With `menu` (the server's menu token) it also shows the menu button; clicking it asks MENU_URL on
/// this computer's TalkNap, which opens its menu at the cursor. That one request is the only one the page can
/// make, and only when clicked. Without `menu`: no button, no requests at all.
pub fn html(menu: Option<&str>) -> String {
    let ((sn, sd), (inum, iden)) = (SIDEBAR_PER_SLOT, ICON_PER_SLOT);
    // Sidebar part width (--sb) and button size (--ic) from the slot height, again on every resize.
    let size = format!(
        "<script>var size=function(){{var s=document.documentElement.style;\
s.setProperty('--sb',(innerHeight*{sn}/{sd})+'px');s.setProperty('--ic',(innerHeight*{inum}/{iden})+'px')}};\
size();window.addEventListener('resize',size);</script>"
    );
    // The button sits in the sidebar part, under KakaoTalk's own sidebar icons, drawn like them: the app icon as
    // a grey icon (assets/icon-line.svg).
    // Dark mode only on macOS: KakaoTalk for Windows has none, and its web view may still report a dark system.
    let (dark_button, dark_off) = if DARK_MODE {
        ("@media (prefers-color-scheme: dark){#kah{color:#b9b9b9}#kah:hover{background:rgba(255,255,255,.05)}}".to_string(),
         format!("@media (prefers-color-scheme: dark){{.off #kah{{color:{INACTIVE_DARK}}}}}"))
    } else { (String::new(), String::new()) };
    // The state stream (dims the button). macOS also says how wide the ad slot is, which is the main window's
    // width: the app tells KakaoTalk's main window from its other windows (chat rooms, settings) by it, and
    // KakaoTalk dims its icons while one of those is in front. Sent again (a new stream) when the width changes.
    let on_state = format!("function(e){{clearTimeout(kt);var off=e.data==='inactive',c=document.documentElement.classList;\
if(off)c.add('off');else kt=setTimeout(function(){{c.remove('off')}},{ACTIVE_DELAY_MS})}}");
    let state = match menu {
        Some(token) if SEND_WIDTH => format!("var kt,es,ew,rt;function st(){{var w=innerWidth;if(w===ew)return;ew=w;\
if(es)es.close();try{{es=new EventSource('{STATE_URL}?t={token}&w='+w);es.onmessage={on_state}}}catch(e){{}}}}\
st();window.addEventListener('resize',function(){{clearTimeout(rt);rt=setTimeout(st,300)}});"),
        Some(token) => format!("var kt;try{{new EventSource('{STATE_URL}?t={token}').onmessage={on_state}}}catch(e){{}}"),
        None => String::new(),
    };
    let button = match menu {
        Some(token) => format!(
            "<style>#kah{{position:fixed;top:50%;left:calc(var(--sb,{SIDEBAR_WIDTH}px)/2);width:var(--ic,19px);\
height:var(--ic,19px);padding:calc(var(--ic,19px)*{HOVER_PAD});border-radius:50%;{HOVER_REPAINT}transform:translate(-50%,-50%);color:{ACTIVE_LIGHT};cursor:default}}#kah:hover{{background:rgba(0,0,0,{HOVER_LIGHT})}}{dark_button}.off #kah{{color:{INACTIVE_LIGHT}}}{dark_off}</style><svg id=\"kah\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"{STROKE}\" \
stroke-linecap=\"round\"><title>TalkNap</title>{MARK}</svg>\
<script>document.getElementById('kah').addEventListener('click',function(){{\
fetch('{MENU_URL}?t={token}',{{mode:'no-cors',cache:'no-store'}}).catch(function(){{}})}});\
document.addEventListener('contextmenu',function(e){{e.preventDefault()}});\
{state}</script>"
        ),
        None => String::new(),
    };
    let light = format!("background:linear-gradient(to right,{LIGHT_SIDEBAR} var(--sb,{SIDEBAR_WIDTH}px),{LIGHT_LIST} var(--sb,{SIDEBAR_WIDTH}px))");
    let background = if DARK_MODE {
        format!("<meta name=\"color-scheme\" content=\"light dark\"><style>\
html,body{{margin:0;height:100%;overflow:hidden;\
background:linear-gradient(to right,{DARK_SIDEBAR} var(--sb,{SIDEBAR_WIDTH}px),{DARK_LIST} var(--sb,{SIDEBAR_WIDTH}px))}}\
@media (prefers-color-scheme: light){{html,body{{{light}}}}}")
    } else {
        format!("<meta name=\"color-scheme\" content=\"light\"><style>html,body{{margin:0;height:100%;overflow:hidden;{light}}}")
    };
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\">\
{background}</style></head><body>{size}{button}{WEBVIEW_READY}</body></html>"
    )
}

/// Whether the blank ad follows the system's dark mode: macOS, where KakaoTalk does too.
const DARK_MODE: bool = cfg!(target_os = "macos");

/// KakaoTalk for Windows shows the ad in WebView2 and sends it "ReadyToListen"; an ad that doesn't answer
/// "AdLoaded" with result true counts as failed, and KakaoTalk swaps in its built-in fallback banner. Real ads
/// answer it the same way. Does nothing where there is no WebView2 (macOS).
const WEBVIEW_READY: &str = "<script>if(window.chrome&&window.chrome.webview){\
window.chrome.webview.addEventListener('message',\
function(a){try{if(a.data.event.name==='ReadyToListen'){window.chrome.webview.postMessage(\
{event:{name:'AdLoaded',data:{result:true}}})}}catch(e){}})}</script>";

/// Where the ad's event links point: back at this local server (serv.ds.kakao.com resolves here), which answers
/// them with 204. KakaoTalk for Windows rejects an ad without them and shows its fallback banner, so they are filled
/// in the shape the real server uses, but nothing ever leaves the computer.
const LOCAL: &str = "https://serv.ds.kakao.com/ev/";

/// The blank ad's logo asks this to open the app's menu (see server::MENU_PATH).
pub const MENU_URL: &str = "https://serv.ds.kakao.com/talknap/menu";
/// The blank ad listens here for KakaoTalk's window state, to dim the button with KakaoTalk's icons.
pub const STATE_URL: &str = "https://serv.ds.kakao.com/talknap/state";
/// macOS: the state stream also carries the ad slot's width (`&w=`), see `html`.
const SEND_WIDTH: bool = cfg!(target_os = "macos");

/// KakaoTalk's ad placements that get the blank ad: the bottom banner, which can't be removed, only filled.
/// Every other placement (Windows: a popup by the tray, DAN-eKQJX7uDDGCZU531 on KakaoTalk 26.10) gets no ad, so
/// it doesn't open. The ids are in ad-units/<platform>.txt; the signed update feed can add ids later (#10), in
/// case KakaoTalk changes the banner's id between TalkNap releases.
/// macOS: only the bottom banner (DAN-ECTpSP1g9fCcyreq on KakaoTalk for Mac 26.10) was ever requested, also on
/// the first start of the day, so every placement keeps the blank ad.
#[cfg(windows)]
pub fn bottom_banner_units() -> impl Iterator<Item = &'static str> {
    include_str!("../ad-units/windows.txt").lines().map(str::trim).filter(|l| !l.is_empty())
}

/// The settings value that keeps the ids from the signed update feed (comma-separated).
pub const FEED_UNITS: &str = "BannerUnits";

pub fn is_bottom_banner(unit: Option<&str>) -> bool {
    #[cfg(windows)]
    {
        let Some(u) = unit else { return true };   // no id: the old request shape, a banner
        bottom_banner_units().any(|b| b == u)
            || crate::platform::get(FEED_UNITS).is_some_and(|l| l.split(',').any(|b| b == u))
    }
    #[cfg(not(windows))]
    { let _ = unit; true }
}

/// "No ad": an empty list. For a popup placement that means nothing to show.
pub fn no_ad_json() -> String {
    serde_json::json!({ "status": "OK", "id": "00000000-0000-0000-0000-000000000000", "ads": [] }).to_string()
}

/// The /sdk/banner response: only what KakaoTalk checks (checked field by field on the real KakaoTalk 26.10, #7).
/// refreshInterval is a day: there is nothing to refresh (KakaoTalk asks again by itself; this only sets when).
/// Windows: without the top-level `id`, `status` or the ad's `events` it shows its fallback banner; `mimeType` and
/// refreshInterval aren't checked but say what the content is and keep KakaoTalk from asking again sooner.
/// macOS: without `status`, `id`, the ad's `content`, `mimeType` or `type` it shows its fallback banner; `events`
/// isn't checked there but stays (the same links as on Windows, all back at this server).
pub fn response_json(menu: Option<&str>) -> String {
    let events: Vec<_> = ["viewable", "hide", "click", "rendered"]
        .iter()
        .map(|t| serde_json::json!({ "type": t, "url": format!("{LOCAL}{t}") }))
        .collect();
    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut ad = serde_json::json!({ "content": html(menu), "mimeType": "text/html", "events": events });
    #[cfg(target_os = "macos")]
    { ad["type"] = "banner".into(); }
    serde_json::json!({
        "status": "OK",
        "id": "00000000-0000-0000-0000-000000000000",
        "ads": [ad],
        "options": { "ext": { "refreshInterval": "86400" } },
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn response_shape() {
        let v: serde_json::Value = serde_json::from_str(&response_json(None)).unwrap();
        assert_eq!(v["status"], "OK");
        let ad = &v["ads"][0];
        assert_eq!(ad["mimeType"], "text/html");
        // KakaoTalk shows its fallback banner without these
        assert!(v["id"].is_string() && ad["content"].is_string());
        // every link the ad carries points back at the local server
        let links: Vec<String> = ad["events"].as_array().unwrap().iter().map(|e| e["url"].as_str().unwrap().to_string()).collect();
        assert_eq!(links.len(), 4);
        // macOS: KakaoTalk shows its fallback banner without the ad's type
        assert_eq!(ad["type"].as_str(), cfg!(target_os = "macos").then_some("banner"));
        assert!(links.iter().all(|u| u.starts_with(LOCAL)), "{links:?}");
        let html = ad["content"].as_str().unwrap();
        assert!(html.contains(LIGHT_SIDEBAR) && html.contains(&format!("{SIDEBAR_WIDTH}px")));
        // dark colours only where KakaoTalk has a dark mode
        assert_eq!(html.contains(DARK_SIDEBAR) || html.contains("prefers-color-scheme: dark"), DARK_MODE);
        // the only scripts size the sidebar and answer the WebView2 handshake: no network access, no tracking
        assert_eq!(html.matches("<script").count(), 2);
        let ((num, den), (inum, iden)) = (SIDEBAR_PER_SLOT, ICON_PER_SLOT);
        assert!(html.contains(&format!("innerHeight*{num}/{den}")) && html.contains("var(--sb,"));
        assert!(html.contains(&format!("innerHeight*{inum}/{iden}")));
        assert!(html.contains("AdLoaded"));
        for banned in ["http:", "https:", "//", "src=", "fetch", "XMLHttpRequest", "WebSocket", "sendBeacon", "import"] {
            assert!(!html.contains(banned), "blank ad must not load anything: found {banned}");
        }
    }

    #[test]
    fn menu_logo_makes_only_the_local_menu_request() {
        assert!(!html(None).contains("kah"));
        let html = html(Some("0123abcd"));
        assert_eq!(html.matches("<script").count(), 3);
        // exactly two addresses, both on this computer with the token: the menu (on click) and the state stream
        assert_eq!(html.matches("//").count(), 2);
        assert_eq!(html.matches("fetch(").count(), 1);
        assert_eq!(html.matches("EventSource(").count(), 1);
        assert!(html.contains(&format!("{MENU_URL}?t=0123abcd")) && html.contains(&format!("{STATE_URL}?t=0123abcd")));
        assert!(MENU_URL.ends_with("/talknap/menu") && STATE_URL.ends_with("/talknap/state"));
        assert!(MENU_URL.starts_with("https://serv.ds.kakao.com/") && MENU_URL.ends_with(crate::server::MENU_PATH));
        assert!(STATE_URL.starts_with("https://serv.ds.kakao.com/") && STATE_URL.ends_with(crate::server::STATE_PATH));
        for banned in ["http:", "src=", "XMLHttpRequest", "WebSocket", "sendBeacon", "import"] {
            assert!(!html.contains(banned), "found {banned}");
        }
    }
}
