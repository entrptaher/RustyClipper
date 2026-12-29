// swift tests/PNGCorpus.swift target/debug/bloodyclipper
// Seeded, in-memory fixtures. Compare rendered RGBA8 using Core Graphics,
// independently of the worker's Rust PNG decoder and full-depth checks.
import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

guard CommandLine.arguments.count == 2 else { exit(2) }
let executable = URL(fileURLWithPath: CommandLine.arguments[1])
let colorSpace = CGColorSpace(name: CGColorSpace.sRGB)!
var rng: UInt64 = 123_456_789
func random() -> Int {
  rng = rng &* 6_364_136_223_846_793_005 &+ 1
  return Int(rng >> 32)
}
func fixture(_ n: Int) -> Data {
  let w = 17 + random() % 94
  let h = 16 + random() % 85
  var samples = [UInt8](repeating: 255, count: w * h * 4)
  for y in 0..<h {
    for x in 0..<w {
      let i = (y * w + x) * 4
      switch n % 5 {
      case 0:
        // Fine vertical and horizontal lines.
        let shade = UInt8(x % 9 == 0 || y % 13 == 0 ? 0 : 250)
        samples[i] = shade
        samples[i + 1] = shade
        samples[i + 2] = shade
      case 1:
        // Smooth gradient.
        samples[i] = UInt8(x * 255 / w)
        samples[i + 1] = UInt8(y * 255 / h)
        samples[i + 2] = 64
      case 2:
        // Full colour noise.
        for c in 0..<3 { samples[i + c] = UInt8(truncatingIfNeeded: random()) }
      case 3:
        // Repeated palette colours and transparent regions.
        samples[i] = UInt8((x / 7) % 3 * 48)
        samples[i + 1] = UInt8((y / 6) % 4 * 64)
        samples[i + 2] = 180
        samples[i + 3] = (x + y) % 16 < 6 ? 0 : 255
      default:
        // Varying translucent edges on an otherwise uniform swatch.
        samples[i] = 255
        samples[i + 1] = 32
        samples[i + 2] = 75
        samples[i + 3] = UInt8((x + y) * 255 / (w + h))
      }
    }
  }
  let image = CGImage(
    width: w, height: h, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: w * 4,
    space: colorSpace, bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.last.rawValue),
    provider: CGDataProvider(data: Data(samples) as CFData)!, decode: nil, shouldInterpolate: false,
    intent: .defaultIntent)!
  let data = NSMutableData()
  let dest = CGImageDestinationCreateWithData(data, UTType.png.identifier as CFString, 1, nil)!
  CGImageDestinationAddImage(dest, image, nil)
  precondition(CGImageDestinationFinalize(dest))
  return data as Data
}

func decoded(_ data: Data) -> (Int, Int, [UInt8]) {
  let source = CGImageSourceCreateWithData(data as CFData, nil)!
  let image = CGImageSourceCreateImageAtIndex(source, 0, nil)!
  let w = image.width
  let h = image.height
  var rgba = [UInt8](repeating: 0, count: w * h * 4)
  rgba.withUnsafeMutableBytes { ptr in
    let context = CGContext(
      data: ptr.baseAddress, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
      space: colorSpace, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
  }
  return (w, h, rgba)
}
var total = 0
var after = 0
var smaller = 0
for i in 0..<100 {
  try autoreleasepool {
    let data = fixture(i)
    let process = Process()
    process.executableURL = executable
    process.arguments = ["--png-worker"]
    let input = Pipe()
    let output = Pipe()
    process.standardInput = input
    process.standardOutput = output
    try process.run()
    input.fileHandleForWriting.write(data)
    input.fileHandleForWriting.closeFile()
    let result = output.fileHandleForReading.readDataToEndOfFile()
    process.waitUntilExit()
    guard process.terminationStatus == 0 else {
      print("Worker failed on fixture", i)
      exit(1)
    }
    if !result.isEmpty {
      guard result.count < data.count, decoded(data) == decoded(result) else {
        print("Verification failed on fixture", i)
        exit(1)
      }
      smaller += 1
    }
    total += data.count
    after += result.isEmpty ? data.count : result.count
  }
}
print(
  "100 generated PNGs verified · smaller", smaller, "skipped", 100 - smaller, "input bytes", total,
  "output bytes", after)
