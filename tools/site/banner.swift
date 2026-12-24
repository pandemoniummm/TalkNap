// usage: swift tools/site/banner.swift (macOS, from the repository root)
// Draws the README banner, assets/readme/banner-{light,dark}.svg, in the look of site/index.html and og.html.
// GitHub shows an SVG without web fonts, so the words are drawn as outlines (Pretendard, loaded from the web as
// og.html does) and look the same on every computer.
import AppKit
import CoreText

let fontURL = URL(string: "https://cdn.jsdelivr.net/gh/orioncactus/pretendard@v1.3.9/packages/pretendard/dist/web/variable/woff2/PretendardVariable.woff2")!
let red = "#e24e38"
let mark = "M1 0h3a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1v-6a1 1 0 0 1 1-1ZM2.5.5a1 1 0 1 0 0 2a1 1 0 1 0 0-2Z"
let tag = "M9 0h68a9 9 0 0 1 9 9v132a9 9 0 0 1-9 9h-68a9 9 0 0 1-9-9v-132a9 9 0 0 1 9-9ZM43 10a8 8 0 1 0 0 16a8 8 0 1 0 0-16Z"

func fail(_ why: String) -> Never { FileHandle.standardError.write(Data("banner.swift: \(why)\n".utf8)); exit(1) }

guard let data = try? Data(contentsOf: fontURL) else { fail("the font did not load") }
guard let base = (CTFontManagerCreateFontDescriptorsFromData(data as CFData) as? [CTFontDescriptor])?.first else { fail("not a font") }

func num(_ v: CGFloat) -> String {
    let s = String(format: "%.1f", Double(v))
    return s == "-0.0" ? "0" : s.hasSuffix(".0") ? String(s.dropLast(2)) : s
}

/// The outline of `text` with its baseline starting at (x, y), or centred on x, and where it ends.
func outline(_ text: String, _ x: CGFloat, _ y: CGFloat, size: CGFloat, weight: Int, spacing: CGFloat, centred: Bool = false) -> (d: String, end: CGFloat) {
    let wght = 0x77676874   // 'wght'
    let descriptor = CTFontDescriptorCreateCopyWithAttributes(base, [kCTFontVariationAttribute: [wght: weight]] as CFDictionary)
    let font = CTFontCreateWithFontDescriptor(descriptor, size, nil)
    let line = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: [
        NSAttributedString.Key(kCTFontAttributeName as String): font, NSAttributedString.Key(kCTKernAttributeName as String): spacing]))
    let width = CGFloat(CTLineGetTypographicBounds(line, nil, nil, nil))
    let left = centred ? x - (width - spacing) / 2 : x
    var d = ""
    for run in CTLineGetGlyphRuns(line) as! [CTRun] {
        let used = (CTRunGetAttributes(run) as NSDictionary)[kCTFontAttributeName as String] as! CTFont
        guard (CTFontCopyFamilyName(used) as String).contains("Pretendard") else { fail("\(text): drawn with \(CTFontCopyFamilyName(used))") }
        let count = CTRunGetGlyphCount(run)
        var glyphs = [CGGlyph](repeating: 0, count: count), at = [CGPoint](repeating: .zero, count: count)
        CTRunGetGlyphs(run, CFRange(), &glyphs)
        CTRunGetPositions(run, CFRange(), &at)
        for i in 0..<count {
            func p(_ q: CGPoint) -> String { "\(num(left + at[i].x + q.x)) \(num(y - at[i].y - q.y))" }
            CTFontCreatePathForGlyph(used, glyphs[i], nil)?.applyWithBlock { e in
                let q = e.pointee.points
                switch e.pointee.type {
                case .moveToPoint: d += "M" + p(q[0])
                case .addLineToPoint: d += "L" + p(q[0])
                case .addQuadCurveToPoint: d += "Q" + p(q[0]) + " " + p(q[1])
                case .addCurveToPoint: d += "C" + p(q[0]) + " " + p(q[1]) + " " + p(q[2])
                case .closeSubpath: d += "Z"
                @unknown default: fail("unknown path element")
                }
            }
        }
    }
    return (d, left + width)
}

let name = outline("TalkNap", 108, 85, size: 30, weight: 600, spacing: -0.6).d
let title = outline("카톡 광고, ", 66, 252, size: 116, weight: 600, spacing: -6.5)
let titleEnd = outline("비웠어요.", title.end, 252, size: 116, weight: 600, spacing: -6.5)
let line = outline("광고 자리를 빈 칸으로 바꿔 줍니다 · Windows · macOS", 72, 336, size: 27, weight: 500, spacing: -0.3).d
let tagTitle = outline("방해 금지", 43, 94, size: 19, weight: 700, spacing: -0.9, centred: true).d
if titleEnd.end > 980 { fail("the title runs into the tag: \(titleEnd.end)") }

for (theme, back, ink, grey, string) in [("light", "#ecebe7", "#141414", "#6b6a66", "#aaa8a1"), ("dark", "#1f1f1e", "#f2f1ed", "#9b9a95", "#6b6a66")] {
    let svg = """
    <svg xmlns="http://www.w3.org/2000/svg" width="1280" height="400" viewBox="0 0 1280 400">
      <!-- README banner (\(theme)), made by tools/site/banner.swift. The words are outlines. -->
      <rect width="1280" height="400" rx="24" fill="\(back)"/>
      <path transform="translate(72 56) scale(4.6)" fill="\(ink)" fill-rule="evenodd" d="\(mark)"/>
      <path fill="\(ink)" d="\(name)"/>
      <path fill="\(ink)" d="\(title.d)"/>
      <path fill="\(red)" d="\(titleEnd.d)"/>
      <path fill="\(grey)" d="\(line)"/>
      <g transform="translate(1010 46) rotate(-4 86 36) scale(2)">
        <path fill="\(red)" fill-rule="evenodd" d="\(tag)"/>
        <path fill="#ffffff" d="\(tagTitle)"/>
      </g>
      <path stroke="\(string)" stroke-width="4" d="M1096 0V67"/>
    </svg>

    """
    let path = "assets/readme/banner-\(theme).svg"
    do { try svg.write(toFile: path, atomically: true, encoding: .utf8) } catch { fail("\(error)") }
    print(path, svg.utf8.count, "bytes")
}
