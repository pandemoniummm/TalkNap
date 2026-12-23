# usage: python3 tools/site/window.py (from anywhere, no packages needed)
# Draws the README's KakaoTalk windows, assets/readme/kakaotalk[-ad]-{light,dark}.svg: the bottom slot with an ad
# and emptied by TalkNap. Sizes and colours are measured on KakaoTalk for Mac at 2x (window 400x640 pt); the ad and
# the chats are made up. The menu button is banner.rs's (macOS: ICON_PER_SLOT 25/100, STROKE 1.37): if the icon
# changes, change BUTTON and run this again.
from math import cos, pi, sin
from pathlib import Path

OUT = Path(__file__).resolve().parents[2] / "assets" / "readme"
FONT = "Pretendard, 'Apple SD Gothic Neo', 'Malgun Gothic', 'Noto Sans KR', sans-serif"
BUTTON = ('<rect x="7.375" y="4" width="9.25" height="16" rx="1.25"/>'
          '<circle cx="12" cy="8.5" r="1.75" fill="currentColor" stroke="none"/>')

THEMES = {
    "light": dict(side="#f5f5f5", list="#ffffff", line="#ebebeb", edge="#000000", edge_o=.18, shadow=.4, title="#000000",
                  on="#1a1a1a", on_text="#ffffff", pill="#f5f5f5", a="#d3d3d3", b="#e3e3e3", tab="#d1d1d1", tab_on="#717171",
                  head="#b2b2b2", icon="#595959"),
    "dark": dict(side="#2d2d2d", list="#222222", line="#383838", edge="#ffffff", edge_o=.14, shadow=.72, title="#ffffff",
                 on="#eeeeee", on_text="#1a1a1a", pill="#2d2d2d", a="#434343", b="#373737", tab="#898989", tab_on="#eeeeee",
                 head="#ededed", icon="#b9b9b9"),
}
ROWS = [(190, 300), (230, 140), (160, 250), (210, 180), (150, 280), (200, 120)]   # name and message bar widths


def gear(cx, cy):
    pts = []
    for k in range(60):
        t = 2 * pi * k / 60
        r = 14.8 + 1.6 * cos(6 * t)
        pts.append(f"{cx + r * sin(t):.1f} {cy - r * cos(t):.1f}")
    return f'<path d="M{"L".join(pts)}Z"/><circle cx="{cx}" cy="{cy}" r="5.3"/>'


def window(c, ad):
    rows = "".join(
        f'<g transform="translate(0 {296 + 147 * i})"><rect x="308" width="90" height="90" rx="34" fill="{c["a"]}"/>'
        f'<rect x="422" y="12" width="{n}" height="26" rx="13" fill="{c["a"]}"/>'
        f'<rect x="422" y="54" width="{m}" height="22" rx="11" fill="{c["b"]}"/>'
        f'<rect x="802" y="14" width="70" height="20" rx="10" fill="{c["b"]}"/></g>\n    '
        for i, (n, m) in enumerate(ROWS))
    pills = "".join(f'<rect x="{x}" y="194" width="{w}" height="64" rx="32" fill="{c["pill"]}"/>'
                    for x, w in [(414, 130), (558, 120), (692, 96), (802, 130)])
    if ad:
        slot = f'''<rect x="112" y="1155" width="800" height="201" fill="#f3f3f3"/>
    <rect x="132" y="1175" width="760" height="161" rx="22" fill="url(#ad)"/>
    <rect x="185" y="1227" width="406" height="21" rx="10.5" fill="#fcfcfc"/><rect x="185" y="1264" width="249" height="21" rx="10.5" fill="#fcfcfc"/>
    <rect x="820" y="1191" width="56" height="30" rx="15" fill="#ffffff"/>
    <text x="848" y="1214" text-anchor="middle" font-size="22" font-weight="700" fill="#7a5bd6">AD</text>'''
    else:
        slot = f'''<path d="M112 1155H267" stroke="{c["line"]}" stroke-width="2"/>
    <g transform="translate(190 1256) scale({50 / 24:.4f}) translate(-12 -12)" color="{c["icon"]}" fill="none" stroke="currentColor" stroke-width="1.37">{BUTTON}</g>'''
    gradient = '''
    <linearGradient id="ad"><stop stop-color="#c8b9ff"/><stop offset="1" stop-color="#ffa6c9"/></linearGradient>''' if ad else ""
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1504" viewBox="0 0 1024 1504">
  <!-- Made by tools/site/window.py; change that, not this file. -->
  <defs>
    <clipPath id="win"><rect x="112" y="76" width="800" height="1280" rx="40"/></clipPath>
    <filter id="blur" x="-30%" y="-20%" width="160%" height="140%"><feGaussianBlur stdDeviation="39"/></filter>{gradient}
  </defs>
  <rect x="112" y="110" width="800" height="1280" rx="40" fill="#000000" fill-opacity="{c["shadow"]}" filter="url(#blur)"/>
  <g clip-path="url(#win)" font-family="{FONT}">
    <rect x="112" y="76" width="800" height="1280" fill="{c["list"]}"/>
    <rect x="112" y="76" width="156" height="1280" fill="{c["side"]}"/>
    <path d="M267 76V1155" stroke="{c["line"]}" stroke-width="2"/>
    <circle cx="144" cy="108" r="14" fill="#ff5f57"/><circle cx="190" cy="108" r="14" fill="#febc2e"/><circle cx="236" cy="108" r="14" fill="#28c840"/>
    <g fill="{c["tab"]}"><circle cx="189" cy="223.6" r="12"/><path d="M169 250C170 243 178 238 189 238S208 243 209 250C209.3 254 206 255 202 255.4C194 256.2 184 256.2 176 255.4C172 255 168.7 254 169 250Z"/>
      <circle cx="172" cy="450" r="5.3"/><circle cx="189" cy="450" r="5.3"/><circle cx="206" cy="450" r="5.3"/></g>
    <g fill="{c["tab_on"]}"><ellipse cx="188" cy="347.4" rx="21" ry="18.6"/><path d="M174.4 357V367C174.4 369.6 177 370.6 179.2 369.2L187 364Z"/></g>
    <g fill="none" stroke="{c["icon"]}" stroke-width="2.85" stroke-linejoin="round"><path d="M176.6 994.5a12.4 12.4 0 0 1 24.8 0V1000c0 2.5 1.6 5 1.6 6.6q0 1.6-1.6 1.6H176.6q-1.6 0-1.6-1.6c0-1.6 1.6-4.1 1.6-6.6Z"/><path d="M183.2 1008.5a5.8 6.6 0 0 0 11.6 0"/>
      {gear(188.6, 1078.3)}</g>
    <text x="307" y="142" font-size="31" font-weight="700" fill="{c["title"]}">채팅</text>
    <path d="M376 130H388L382 136.5Z" fill="{c["title"]}" stroke="{c["title"]}" stroke-width="3" stroke-linejoin="round"/>
    <g fill="none" stroke="{c["head"]}" stroke-width="2.85" stroke-linecap="round" stroke-linejoin="round"><circle cx="766.3" cy="130.2" r="12.9"/><path d="M775.6 139.5L784.7 148.8"/>
      <path d="M859.3 121.4C856 118.8 852 117.2 847.3 117.2C838 117.2 830.3 123 830.3 130.2C830.3 135 832.7 138.8 836.4 141.6V146.8C836.4 148.6 838 149.2 839.4 148.3L843.9 145C849 145.6 853.6 144.4 857.4 141.9M855.8 132H866.6M861.2 126.6V137.4"/></g>
    <rect x="308" y="194" width="94" height="64" rx="32" fill="{c["on"]}"/><text x="355" y="234.5" text-anchor="middle" font-size="24" font-weight="600" fill="{c["on_text"]}">전체</text>
    {pills}
    {rows}{slot}
  </g>
  <rect x="112.5" y="76.5" width="799" height="1279" rx="39.5" fill="none" stroke="{c["edge"]}" stroke-opacity="{c["edge_o"]}"/>
</svg>
'''


for name, colours in THEMES.items():
    for ad in (False, True):
        path = OUT / f"kakaotalk{'-ad' if ad else ''}-{name}.svg"
        path.write_text(window(colours, ad), encoding="utf-8")
        print(path.name, path.stat().st_size)
