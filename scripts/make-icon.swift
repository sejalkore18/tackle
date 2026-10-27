import Foundation
import CoreGraphics
import ImageIO
import UniformTypeIdentifiers

// Draw in an explicit sRGB bitmap so exports do not depend on the Mac's display
// profile. Match ACCENT (#998FFF) and BG (#121318) in src/main.rs.
let destination = CommandLine.arguments[1]
let runtimeDestination = CommandLine.arguments.count > 2 ? CommandLine.arguments[2] : nil
try FileManager.default.createDirectory(atPath: destination, withIntermediateDirectories: true)
let colorSpace = CGColorSpace(name: CGColorSpace.sRGB)!
for size in [16, 32, 128, 256, 512] {
    for scale in [1, 2] {
        let pixels = size * scale
        let context = CGContext(
            data: nil, width: pixels, height: pixels,
            bitsPerComponent: 8, bytesPerRow: pixels * 4, space: colorSpace,
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        )!
        let p = CGFloat(pixels)
        let box = CGRect(x: p * 0.06, y: p * 0.06, width: p * 0.88, height: p * 0.88)
        context.setFillColor(CGColor(srgbRed: 153.0 / 255.0, green: 143.0 / 255.0, blue: 1, alpha: 1))
        context.addPath(CGPath(roundedRect: box, cornerWidth: p * 0.20, cornerHeight: p * 0.20, transform: nil))
        context.fillPath()
        context.setStrokeColor(CGColor(srgbRed: 18.0 / 255.0, green: 19.0 / 255.0, blue: 24.0 / 255.0, alpha: 1))
        context.setLineWidth(p * 0.085)
        context.setLineCap(.round)
        context.move(to: CGPoint(x: p * 0.29, y: p * 0.63))
        context.addLine(to: CGPoint(x: p * 0.71, y: p * 0.63))
        context.move(to: CGPoint(x: p * 0.5, y: p * 0.63))
        context.addLine(to: CGPoint(x: p * 0.5, y: p * 0.28))
        context.strokePath()
        let image = context.makeImage()!
        let suffix = scale == 2 ? "@2x" : ""
        var outputs = ["\(destination)/icon_\(size)x\(size)\(suffix).png"]
        if size == 256 && scale == 2, let runtimeDestination { outputs.append(runtimeDestination) }
        for output in outputs {
            let png = CGImageDestinationCreateWithURL(URL(fileURLWithPath: output) as CFURL, UTType.png.identifier as CFString, 1, nil)!
            CGImageDestinationAddImage(png, image, nil)
            guard CGImageDestinationFinalize(png) else { fatalError("Failed to export \(output)") }
        }
    }
}
