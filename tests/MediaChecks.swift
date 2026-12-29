// swift tests/MediaChecks.swift <path-to-MediaWorker>
// Local synthetic fixtures only. No Finder, clipboard or network interaction.
import AppKit
import ImageIO
import PDFKit
import UniformTypeIdentifiers

guard CommandLine.arguments.count == 2 else {
  print("Pass the MediaWorker path")
  exit(2)
}
let worker = URL(fileURLWithPath: CommandLine.arguments[1])
let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
try FileManager.default.createDirectory(at: root, withIntermediateDirectories: false)
defer { try? FileManager.default.removeItem(at: root) }
func run(_ input: URL, _ options: [String: Any], fail: Bool = false) throws -> URL {
  let dir = root.appendingPathComponent(UUID().uuidString)
  try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: false)
  try JSONSerialization.data(withJSONObject: options).write(
    to: dir.appendingPathComponent("recipe.json"))
  let p = Process()
  p.executableURL = worker
  p.arguments = [input.path, dir.path, "balanced"]
  let output = Pipe()
  p.standardOutput = output
  try p.run()
  let text = String(decoding: output.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
  p.waitUntilExit()
  guard fail ? p.terminationStatus == 2 : p.terminationStatus == 0,
    let ext = text.split(separator: "\n").last
  else {
    print("Failed", input.lastPathComponent, options, p.terminationStatus, text)
    exit(1)
  }
  print(input.lastPathComponent, ext)
  return dir.appendingPathComponent("result." + String(ext))
}

let frames = root.appendingPathComponent("animation.gif")
let dest = CGImageDestinationCreateWithURL(
  frames as CFURL, UTType.gif.identifier as CFString, 4, nil)!
CGImageDestinationSetProperties(
  dest, [kCGImagePropertyGIFDictionary: [kCGImagePropertyGIFLoopCount: 0]] as CFDictionary)
let context = CGContext(
  data: nil, width: 144, height: 96, bitsPerComponent: 8, bytesPerRow: 576,
  space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
for i in 0..<4 {
  context.setFillColor(red: 0.13, green: 0.12, blue: 0.10, alpha: 1)
  context.fill(CGRect(x: 0, y: 0, width: 144, height: 96))
  context.setFillColor(red: 0.95, green: 0.1, blue: 0.2, alpha: 1)
  context.fillEllipse(in: CGRect(x: 4 + i * 27, y: 34, width: 25, height: 25))
  CGImageDestinationAddImage(
    dest, context.makeImage()!,
    [kCGImagePropertyGIFDictionary: [kCGImagePropertyGIFDelayTime: 0.10 + Double(i) * 0.01]]
      as CFDictionary)
}
precondition(CGImageDestinationFinalize(dest))
let gif = try run(frames, ["max_edge": 96])
precondition(CGImageSourceGetCount(CGImageSourceCreateWithURL(gif as CFURL, nil)!) == 4)
let webp = try run(frames, ["image": "webp", "strip": true])
precondition(CGImageSourceGetCount(CGImageSourceCreateWithURL(webp as CFURL, nil)!) == 4)
_ = try run(webp, ["max_edge": 64])
_ = try run(frames, ["image": "jpg"], fail: true)

let jpeg = root.appendingPathComponent("gps.jpg")
let jpg = CGImageDestinationCreateWithURL(
  jpeg as CFURL, UTType.jpeg.identifier as CFString, 1, nil)!
let tags: [CFString: Any] = [
  kCGImagePropertyGPSLongitude: 1.25, kCGImagePropertyGPSLongitudeRef: "E",
  kCGImagePropertyGPSLatitude: 0.5, kCGImagePropertyGPSLatitudeRef: "N",
]
CGImageDestinationAddImage(
  jpg, context.makeImage()!, [kCGImagePropertyGPSDictionary: tags] as CFDictionary)
precondition(CGImageDestinationFinalize(jpg))
func gps(_ path: URL) -> Bool {
  let src = CGImageSourceCreateWithURL(path as CFURL, nil)!
  let fields = CGImageSourceCopyPropertiesAtIndex(src, 0, nil) as! [CFString: Any]
  return fields[kCGImagePropertyGPSDictionary] != nil
}
precondition(gps(jpeg))
let privateURL = try run(jpeg, ["strip": true, "max_edge": 80])
precondition(!gps(privateURL))

let svg = root.appendingPathComponent("drop.svg")
try
  "<svg xmlns='http://www.w3.org/2000/svg' width='64' height='64'><circle cx='32' cy='32' r='10' fill='red'/></svg>"
  .write(to: svg, atomically: true, encoding: .utf8)
let svgPNG = try run(svg, [:])
precondition(svgPNG.pathExtension == "png")
try
  "<svg xmlns='http://www.w3.org/2000/svg' width='40' height='40'><image href='file:///nonexistent'/></svg>"
  .write(to: svg, atomically: true, encoding: .utf8)
_ = try run(svg, [:], fail: true)

let doc = PDFDocument()
let page = PDFPage(
  image: NSImage(cgImage: context.makeImage()!, size: NSSize(width: 144, height: 96)))!
let link = PDFAnnotation(
  bounds: NSRect(x: 10, y: 10, width: 40, height: 20), forType: .link, withProperties: nil)
link.url = URL(string: "https://example.invalid/")
page.addAnnotation(link)
doc.insert(page, at: 0)
doc.documentAttributes = [PDFDocumentAttribute.authorAttribute: "Test Author"]
let file = root.appendingPathComponent("with-link.pdf")
precondition(doc.write(to: file))
let safe = try run(file, ["strip": true])
let checked = PDFDocument(url: safe)!
precondition(checked.page(at: 0)?.annotations.first?.url == link.url)
precondition(
  (checked.documentAttributes?[PDFDocumentAttribute.authorAttribute] as? String ?? "").isEmpty)
print("Media checks passed.")
