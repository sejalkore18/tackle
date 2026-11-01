import AppKit
import WebKit
import ImageIO
import UniformTypeIdentifiers

// Render local SVG with macOS WebKit, including SVG filters and transparency.
// Usage: swift scripts/render-svg.swift input.svg output.png [pixels]
let input = URL(fileURLWithPath: CommandLine.arguments[1])
let output = URL(fileURLWithPath: CommandLine.arguments[2])
let pixels = Int(CommandLine.arguments.count > 3 ? CommandLine.arguments[3] : "1024")!
let svg = try String(contentsOf: input, encoding: .utf8)
let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
let web = WKWebView(frame: CGRect(x: 0, y: 0, width: pixels, height: pixels))
web.setValue(false, forKey: "drawsBackground")
let window = NSWindow(contentRect: web.frame, styleMask: .borderless, backing: .buffered, defer: false)
window.setFrameOrigin(NSPoint(x: -10000, y: -10000))
window.contentView = web
window.orderBack(nil)
class Renderer: NSObject, WKNavigationDelegate {
    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) {
            let config = WKSnapshotConfiguration()
            config.rect = webView.bounds
            config.snapshotWidth = NSNumber(value: pixels)
            webView.takeSnapshot(with: config) { image, error in
                guard let image, let cg = image.cgImage(forProposedRect: nil, context: nil, hints: nil) else {
                    fputs("SVG rendering failed: \(String(describing: error))\n", stderr)
                    exit(1)
                }
                let context = CGContext(data: nil, width: pixels, height: pixels, bitsPerComponent: 8, bytesPerRow: pixels * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
                context.interpolationQuality = .high
                context.draw(cg, in: CGRect(x: 0, y: 0, width: pixels, height: pixels))
                let png = CGImageDestinationCreateWithURL(output as CFURL, UTType.png.identifier as CFString, 1, nil)!
                CGImageDestinationAddImage(png, context.makeImage()!, nil)
                guard CGImageDestinationFinalize(png) else { fatalError("PNG export failed") }
                app.terminate(nil)
            }
        }
    }
}
let renderer = Renderer()
web.navigationDelegate = renderer
web.loadHTMLString("<html><head><meta name='viewport' content='width=device-width,initial-scale=1'><style>html,body{margin:0;width:100%;height:100%;background:transparent}svg{width:100%;height:100%;display:block}</style></head><body>\(svg)</body></html>", baseURL: input.deletingLastPathComponent())
DispatchQueue.main.asyncAfter(deadline: .now() + 20) { fputs("SVG renderer timed out\n", stderr); exit(1) }
app.run()
