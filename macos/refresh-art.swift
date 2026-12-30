// Run from the repository root after editing assets/icon.svg.
import AppKit

let svg = try String(contentsOfFile: "assets/icon.svg", encoding: .utf8)
let page = String(svg[svg.range(of: "<g ")!.lowerBound..<svg.range(of: "</svg>")!.lowerBound])
let background = """
<linearGradient id="base" x1=".25" y1="0" x2=".75" y2="1">
      <stop stop-color="#463124"/><stop offset="1" stop-color="#170f0b"/>
    </linearGradient>
  </defs>
  <rect x="3" y="3" width="94" height="94" rx="22" fill="url(#base)" stroke="#573b2b" stroke-width=".6"/>
  <g transform="translate(12 12) scale(.76)">
"""
let launcher = svg.replacingOccurrences(of: "</defs>", with: background)
    .replacingOccurrences(of: "</svg>", with: "</g>\n</svg>")
try launcher.write(toFile: "assets/rustyclipper.svg", atomically: true, encoding: .utf8)

func raster(_ source: String, _ pixels: Int, _ name: String) throws {
    let image = NSImage(data: Data(source.utf8))!
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels,
        bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
        colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    image.draw(in: NSRect(x: 0, y: 0, width: pixels, height: pixels))
    NSGraphicsContext.restoreGraphicsState()
    try rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: name))
}
try raster(svg, 256, "assets/fold.png")
for size in [192, 512] {
    try raster(launcher, size, "web/icon-\(size).png")
}
let path = "web/index.html"
var html = try String(contentsOfFile: path, encoding: .utf8)
let start = html.range(of: "<!-- mark -->")!.upperBound
let end = html.range(of: "<!-- /mark -->")!.lowerBound
let symbol = svg.replacingOccurrences(of: "width=\"512\" height=\"512\"", with: "width=\"0\" height=\"0\" style=\"position:absolute\" aria-hidden=\"true\"")
    .replacingOccurrences(of: page, with: "<symbol id=\"fold\" viewBox=\"0 0 100 100\">\n\(page)</symbol>\n")
html.replaceSubrange(start..<end, with: "\n\(symbol)    ")
try html.write(toFile: path, atomically: true, encoding: .utf8)
