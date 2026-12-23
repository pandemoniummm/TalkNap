// usage: swift tools/site/og.swift (macOS, from the repository root). Draws tools/site/og.html into site/og.png, 1200x630.
import AppKit
import WebKit

let root = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
let (w, h) = (1200, 630)

func fail(_ why: String) -> Never { FileHandle.standardError.write(Data("og.swift: \(why)\n".utf8)); exit(1) }

final class Page: NSObject, WKNavigationDelegate {
    func webView(_ view: WKWebView, didFinish navigation: WKNavigation!) {
        // the font comes from the web: without it the picture would quietly use another one
        view.callAsyncJavaScript("await document.fonts.ready; await Promise.all([...document.images].map(i => i.decode())); return [...document.fonts].some(f => f.status === 'loaded')",
                                 arguments: [:], in: nil, in: .page) { result in
            guard case .success(let loaded) = result, loaded as? Bool == true else { fail("the font or the window did not load: \(result)") }
            view.takeSnapshot(with: nil) { image, error in
                guard let image else { fail("no snapshot: \(String(describing: error))") }
                let context = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                        bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
                context.interpolationQuality = .high
                context.draw(image.cgImage(forProposedRect: nil, context: nil, hints: nil)!, in: CGRect(x: 0, y: 0, width: w, height: h))
                let png = NSBitmapImageRep(cgImage: context.makeImage()!).representation(using: .png, properties: [:])!
                try! png.write(to: root.appendingPathComponent("site/og.png"))
                print("site/og.png \(png.count) bytes")
                exit(0)
            }
        }
    }
    func webView(_ view: WKWebView, didFail navigation: WKNavigation!, withError error: Error) { fail("\(error)") }
    func webView(_ view: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) { fail("\(error)") }
}

let app = NSApplication.shared
app.setActivationPolicy(.prohibited)   // no Dock icon, never takes the focus
let page = Page()
let view = WKWebView(frame: NSRect(x: 0, y: 0, width: w, height: h))
view.navigationDelegate = page
view.loadFileURL(root.appendingPathComponent("tools/site/og.html"), allowingReadAccessTo: root)
DispatchQueue.main.asyncAfter(deadline: .now() + 30) { fail("timed out") }
app.run()
