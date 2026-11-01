import Foundation
import CoreGraphics
import ImageIO
import UniformTypeIdentifiers

// Resize the approved SVG render into every standard macOS icon representation.
// Usage: swift scripts/make-icon.swift /tmp/Tackle.iconset assets/Tackle.png
let destination = CommandLine.arguments[1]
let source = CommandLine.arguments.count > 2 ? CommandLine.arguments[2] : "assets/Tackle.png"
try FileManager.default.createDirectory(atPath: destination, withIntermediateDirectories: true)
guard let data = CGImageSourceCreateWithURL(URL(fileURLWithPath: source) as CFURL, nil),
      let artwork = CGImageSourceCreateImageAtIndex(data, 0, nil) else {
    fatalError("Cannot read icon artwork at \(source)")
}
let colorSpace = CGColorSpace(name: CGColorSpace.sRGB)!
for size in [16, 32, 128, 256, 512] {
    for scale in [1, 2] {
        let pixels = size * scale
        let context = CGContext(data: nil, width: pixels, height: pixels,
            bitsPerComponent: 8, bytesPerRow: pixels * 4, space: colorSpace,
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        context.interpolationQuality = .high
        context.draw(artwork, in: CGRect(x: 0, y: 0, width: pixels, height: pixels))
        let suffix = scale == 2 ? "@2x" : ""
        let output = URL(fileURLWithPath: "\(destination)/icon_\(size)x\(size)\(suffix).png")
        let png = CGImageDestinationCreateWithURL(output as CFURL, UTType.png.identifier as CFString, 1, nil)!
        CGImageDestinationAddImage(png, context.makeImage()!, nil)
        guard CGImageDestinationFinalize(png) else { fatalError("Failed to export \(output)") }
    }
}
