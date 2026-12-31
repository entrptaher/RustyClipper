import AVFoundation
import CoreGraphics
import ImageIO
import PDFKit
import Quartz
import UniformTypeIdentifiers

// One job, one process. The parent owns a private staging directory and is the
// only process that can publish a result beside an original.
struct Failure: Error {
  let message: String
  init(_ message: String) { self.message = message }
}

enum Quality: String {
  case smart, lossless, aggressive, high, balanced, small

  var aggressiveEncoding: Bool { self == .aggressive || self == .small }

  var image: Double {
    switch self {
    case .high: 0.90
    case .smart, .balanced: 0.78
    case .small, .aggressive: 0.60
    case .lossless: 1.0
    }
  }

  var video: String {
    switch self {
    case .high: AVAssetExportPresetHighestQuality
    case .balanced, .smart: AVAssetExportPreset1920x1080
    case .small: AVAssetExportPreset1280x720
    case .aggressive: AVAssetExportPreset960x540
    case .lossless: AVAssetExportPresetPassthrough
    }
  }
}

@main struct MediaWorker {
  let input: URL
  let directory: URL
  let quality: Quality

  func output(_ ext: String) -> URL {
    directory.appendingPathComponent("result." + ext)
  }

  // Match Rune's unpremultiplied RGBA thumbnail format, with an opaque
  // neutral background for documents and transparent sources.
  func preview(_ image: CGImage) throws {
    let side = 80
    var bytes = [UInt8](repeating: 0, count: side * side * 4)
    try bytes.withUnsafeMutableBytes { raw in
      guard
        let ctx = CGContext(
          data: raw.baseAddress, width: side, height: side,
          bitsPerComponent: 8, bytesPerRow: side * 4,
          space: CGColorSpace(name: CGColorSpace.sRGB)!,
          bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
      else { throw Failure("Preview unavailable.") }
      ctx.setFillColor(red: 0.19, green: 0.16, blue: 0.18, alpha: 1)
      ctx.fill(CGRect(x: 0, y: 0, width: side, height: side))
      let scale = CGFloat(side) / CGFloat(max(image.width, image.height))
      let w = CGFloat(image.width) * scale
      let h = CGFloat(image.height) * scale
      ctx.interpolationQuality = .high
      ctx.draw(image, in: CGRect(x: (80 - w) / 2, y: (80 - h) / 2, width: w, height: h))
    }
    try Data(bytes).write(to: directory.appendingPathComponent("preview.rgba"))
  }

  let recipe: [String: Any]
  var attempt = 0.0

  func flag(_ key: String) -> Bool { recipe[key] as? Bool ?? false }
  func number(_ key: String) -> Double { recipe[key] as? Double ?? 0 }
  var limit: Int64 { Int64(min(max(number("target"), 0), Double(1 << 52))) }
  var imageFormat: String { recipe["image"] as? String ?? "" }
  var privateCopy: Bool { flag("strip") }
  func progress(_ percent: Int) {
    print("@\(min(99,percent))")
    fflush(stdout)
  }

  func detail(_ text: String) throws {
    let suffix = privateCopy ? " · Location/author checked" : ""
    try (text + suffix).write(
      to: directory.appendingPathComponent("details"), atomically: true, encoding: .utf8)
  }

  func fileSize(_ url: URL) throws -> Int64 {
    try (FileManager.default.attributesOfItem(atPath: url.path)[.size] as? NSNumber)?.int64Value
      ?? 0
  }

  func sourceImage() throws -> CGImageSource {
    let ext = input.pathExtension.lowercased()
    if ext == "svg" {
      // Accept standalone artwork only. Disallow scripts and external resources.
      guard try fileSize(input) <= 4 * 1024 * 1024 else { throw Failure("SVG is too large.") }
      let data = try Data(contentsOf: input)
      guard let text = String(data: data, encoding: .utf8)?.lowercased(),
        ![
          "<!doctype", "<!entity", "<script", "href", "@import", "<image", "<foreignobject",
          "<style", "<animate", "<?xml-stylesheet",
        ].contains(where: text.contains),
        text.range(of: #"url\s*\(\s*['"]?[^#]"#, options: .regularExpression) == nil,
        let svg = NSImage(data: data), svg.size.width > 0, svg.size.height > 0,
        svg.size.width * svg.size.height <= 16_000_000,
        max(svg.size.width, svg.size.height) <= 32768
      else { throw Failure("Use a self-contained SVG without linked assets.") }
      // NSImage.tiffRepresentation may silently include multiple scale
      // variants of an SVG. Rasterize exactly one bounded representation.
      let w = Int(ceil(svg.size.width))
      let h = Int(ceil(svg.size.height))
      guard
        let bitmap = NSBitmapImageRep(
          bitmapDataPlanes: nil, pixelsWide: w, pixelsHigh: h, bitsPerSample: 8, samplesPerPixel: 4,
          hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0,
          bitsPerPixel: 0),
        let context = NSGraphicsContext(bitmapImageRep: bitmap)
      else { throw Failure("SVG raster unavailable.") }
      NSGraphicsContext.saveGraphicsState()
      NSGraphicsContext.current = context
      svg.draw(in: NSRect(x: 0, y: 0, width: w, height: h))
      NSGraphicsContext.restoreGraphicsState()
      guard let png = bitmap.representation(using: .png, properties: [:]),
        let decoded = CGImageSourceCreateWithData(png as CFData, nil)
      else { throw Failure("SVG preview failed.") }
      return decoded
    }
    guard let source = CGImageSourceCreateWithURL(input as CFURL, nil) else {
      throw Failure("Cannot decode image.")
    }
    return source
  }

  func bitmap(_ source: CGImageSource, _ index: Int, _ side: Int) throws -> CGImage {
    guard
      let image = CGImageSourceCreateThumbnailAtIndex(
        source, index,
        [
          kCGImageSourceCreateThumbnailFromImageAlways: true,
          kCGImageSourceCreateThumbnailWithTransform: true,
          kCGImageSourceThumbnailMaxPixelSize: side,
        ] as CFDictionary)
    else { throw Failure("Cannot decode image.") }
    return image
  }

  func frameMilliseconds(_ source: CGImageSource, _ index: Int, gif: Bool) throws -> Int32 {
    let key = gif ? kCGImagePropertyGIFDictionary : kCGImagePropertyWebPDictionary
    let fields = CGImageSourceCopyPropertiesAtIndex(source, index, nil) as? [CFString: Any]
    let timing = fields?[key] as? [CFString: Any]
    let seconds =
      timing?[gif ? kCGImagePropertyGIFUnclampedDelayTime : kCGImagePropertyWebPUnclampedDelayTime]
      as? Double ?? timing?[gif ? kCGImagePropertyGIFDelayTime : kCGImagePropertyWebPDelayTime]
      as? Double ?? 0.1
    guard seconds.isFinite, seconds >= 0, seconds <= 655.35 else {
      throw Failure("Unsupported animation timing.")
    }
    return max(1, Int32((seconds * 1000).rounded()))
  }

  func loopCount(_ source: CGImageSource, gif: Bool) -> Int {
    let key = gif ? kCGImagePropertyGIFDictionary : kCGImagePropertyWebPDictionary
    let loopKey = gif ? kCGImagePropertyGIFLoopCount : kCGImagePropertyWebPLoopCount
    let props = CGImageSourceCopyProperties(source, nil) as? [CFString: Any]
    return (props?[key] as? [CFString: Any])?[loopKey] as? Int ?? 1
  }

  func animated(_ source: CGImageSource, _ count: Int, _ side: Int) throws -> String {
    guard count <= 600, count * side * side <= 300_000_000,
      ["", "gif", "webp"].contains(imageFormat)
    else {
      throw Failure("Use Auto or WebP to keep animation, or reduce its dimensions.")
    }
    let gif = CGImageSourceGetType(source) as String? == UTType.gif.identifier
    let webp = CGImageSourceGetType(source) as String? == "org.webmproject.webp"
    guard gif || webp else { throw Failure("Multi-page image. Original kept.") }
    let loop = loopCount(source, gif: gif)
    let ext = imageFormat.isEmpty ? (webp && !flag("compatible") ? "webp" : "gif") : imageFormat
    let url = output(ext)
    let delays = try (0..<count).map { try frameMilliseconds(source, $0, gif: gif) }
    if ext == "webp" {
      #if HAS_WEBP
        try animatedWebP(source, side: side, delays: delays, loop: loop, url: url)
      #else
        throw Failure("Animated WebP unavailable. Choose Auto with compatibility enabled.")
      #endif
    } else {
      guard
        let dest = CGImageDestinationCreateWithURL(
          url as CFURL, UTType.gif.identifier as CFString, count, nil)
      else { throw Failure("GIF encoder unavailable.") }
      CGImageDestinationSetProperties(
        dest, [kCGImagePropertyGIFDictionary: [kCGImagePropertyGIFLoopCount: loop]] as CFDictionary)
      for i in 0..<count {
        try autoreleasepool {
          let frame = try bitmap(source, i, side)
          let delay = Double(delays[i]) / 1000
          CGImageDestinationAddImage(
            dest, frame,
            [kCGImagePropertyGIFDictionary: [kCGImagePropertyGIFDelayTime: delay]] as CFDictionary)
          if i % 10 == 0 { progress(i * 95 / count) }
        }
      }
      guard CGImageDestinationFinalize(dest) else { throw Failure("GIF encoding failed.") }
    }
    guard let check = CGImageSourceCreateWithURL(url as CFURL, nil),
      CGImageSourceGetCount(check) == count, loopCount(check, gif: ext == "gif") == loop
    else { throw Failure("Animation verification failed.") }
    for i in 0..<count {
      if privateCopy { try verifyImageMetadata(check, index: i) }
      let delay = try frameMilliseconds(check, i, gif: ext == "gif")
      guard abs(delay - delays[i]) <= 5 else { throw Failure("Frame timing changed. Try WebP.") }
    }
    try preview(bitmap(check, 0, 80))
    try detail("Animated \(ext.uppercased()) · \(count) frames")
    return ext
  }

  #if HAS_WEBP
    func animatedWebP(_ source: CGImageSource, side: Int, delays: [Int32], loop: Int, url: URL)
      throws
    {
      let first = try bitmap(source, 0, side)
      let failure = Failure("Animated WebP encoding failed.")
      var options = WebPAnimEncoderOptions()
      var config = WebPConfig()
      guard WebPAnimEncoderOptionsInit(&options) != 0, WebPConfigInit(&config) != 0 else {
        throw failure
      }
      options.anim_params.loop_count = Int32(clamping: loop)
      config.quality = Float(max(0.36, quality.image - attempt * 0.105) * 100)
      config.method = 4
      let w = Int32(first.width)
      let h = Int32(first.height)
      guard let encoder = WebPAnimEncoderNew(w, h, &options) else { throw failure }
      defer { WebPAnimEncoderDelete(encoder) }
      var timestamp: Int32 = 0
      for (i, delay) in delays.enumerated() {
        try autoreleasepool {
          let frame = try bitmap(source, i, side)
          var picture = WebPPicture()
          guard frame.width == first.width, frame.height == first.height,
            WebPPictureInit(&picture) != 0
          else { throw failure }
          defer { WebPPictureFree(&picture) }
          picture.width = w
          picture.height = h
          picture.use_argb = 1
          let rgba = try rgbaPixels(frame)
          guard WebPPictureImportRGBA(&picture, rgba, 4 * w) != 0,
            WebPAnimEncoderAdd(encoder, &picture, timestamp, &config) != 0
          else { throw failure }
          timestamp += delay
          if i % 10 == 0 { progress(i * 95 / delays.count) }
        }
      }
      var data = WebPData()
      defer { WebPDataClear(&data) }
      guard WebPAnimEncoderAdd(encoder, nil, timestamp, nil) != 0,
        WebPAnimEncoderAssemble(encoder, &data) != 0, let bytes = data.bytes
      else { throw failure }
      try Data(bytes: bytes, count: data.size).write(to: url)
    }
  #endif

  // Sample a small raster. Flat fills together with abrupt transitions
  // indicate interface text or line art that suffers at photo quality.
  func looksLikeGraphic(_ image: CGImage) -> Bool {
    let side = 128
    var bytes = [UInt8](repeating: 0, count: side * side * 4)
    bytes.withUnsafeMutableBytes { raw in
      let context = CGContext(
        data: raw.baseAddress, width: side, height: side, bitsPerComponent: 8,
        bytesPerRow: 4 * side, space: CGColorSpaceCreateDeviceRGB(),
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
      context?.interpolationQuality = .none
      context?.draw(image, in: CGRect(x: 0, y: 0, width: side, height: side))
    }
    var flat = 0
    var jumps = 0
    for i in stride(from: 4, to: bytes.count, by: 4) {
      var distance = 0
      for c in 0..<3 { distance += abs(Int(bytes[i + c]) - Int(bytes[i + c - 4])) }
      if distance < 9 { flat += 1 }
      if distance > 150 { jumps += 1 }
    }
    return flat > side * side / 2 && jumps > side * side / 150
  }

  // Draw the same evenly spaced pixels from both decoded, oriented images.
  // No interpolation: averaging neighbors here would hide compression noise.
  // This is a bounded numeric error sample, not a perceptual guarantee.
  func sample(_ image: CGImage) throws -> [UInt8] {
    let w = min(256, image.width)
    let h = min(256, image.height)
    var pixels = [UInt8](repeating: 0, count: w * h * 4)
    try pixels.withUnsafeMutableBytes { raw in
      guard let ctx = CGContext(
        data: raw.baseAddress, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
        space: CGColorSpace(name: CGColorSpace.sRGB)!,
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
      else { throw Failure("Image sample unavailable.") }
      ctx.interpolationQuality = .none
      ctx.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
    }
    return pixels
  }

  func samplePSNR(_ reference: [UInt8], _ image: CGImage, alpha: Bool) throws -> Double {
    let pixels = try sample(image)
    let channels = alpha ? 4 : 3
    var error = 0
    for i in stride(from: 0, to: pixels.count, by: 4) {
      for c in 0..<channels {
        let diff = Int(reference[i + c]) - Int(pixels[i + c])
        error += diff * diff
      }
    }
    guard error > 0 else { return .infinity }
    return 10 * log10(Double(pixels.count / 4 * channels * 255 * 255) / Double(error))
  }

  func image() throws -> String {
    let source = try sourceImage()
    guard let type = CGImageSourceGetType(source) as String?,
      let meta = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
      let w = meta[kCGImagePropertyPixelWidth] as? Int,
      let h = meta[kCGImagePropertyPixelHeight] as? Int,
      w > 0, h > 0, w <= 50_000_000 / h, max(w, h) <= 32768
    else { throw Failure("Image exceeds safe size.") }
    let count = CGImageSourceGetCount(source)
    var edge = Int(max(0, min(32768, number("max_edge"))))
    edge = edge > 0 ? min(max(w, h), edge) : max(w, h)
    if attempt > 1 && flag("allow_resize") {
      edge = min(edge, max(320, Int(Double(edge) * pow(0.78, Double(attempt - 1)))))
    }
    if count > 1 { return try animated(source, count, edge) }
    let image = try bitmap(source, 0, edge)
    let alpha = ![CGImageAlphaInfo.none, .noneSkipFirst, .noneSkipLast].contains(image.alphaInfo)
    var ext = imageFormat
    let preserve = type == UTType.png.identifier || input.pathExtension.lowercased() == "svg"
    if ext.isEmpty {
      if alpha || preserve {
        ext = "png"
      } else if type == UTType.heic.identifier && !flag("compatible") {
        ext = "heic"
      } else {
        ext = "jpg"
      }
    }
    if alpha && ext == "jpg" { throw Failure("JPEG loses transparency. Choose PNG or WebP.") }
    let url = output(ext)
    var q = quality.image
    let graphic = quality != .aggressive && flag("smart") && (preserve || looksLikeGraphic(image))
    if graphic { q = max(q, 0.88) }
    q = max(graphic ? 0.61 : 0.36, q - attempt * 0.105)
    func encode(_ url: URL, quality q: Double) throws -> CGImage {
      if ext == "webp" {
        #if HAS_WEBP
          try webpEncode(image, q, url)
        #else
          throw Failure("WebP encoder missing from this build.")
        #endif
      } else {
        let types = [
          "heic": UTType.heic.identifier, "avif": "public.avif", "png": UTType.png.identifier,
          "jpg": UTType.jpeg.identifier,
        ]
        guard let id = types[ext],
          let dest = CGImageDestinationCreateWithURL(url as CFURL, id as CFString, 1, nil)
        else { throw Failure("Encoder unavailable on this Mac.") }
        var details: [CFString: Any] = [kCGImageDestinationLossyCompressionQuality: q]
        if !privateCopy {
          for key in [
            kCGImagePropertyGPSDictionary, kCGImagePropertyIPTCDictionary,
            kCGImagePropertyExifDictionary,
          ] {
            if let value = meta[key] { details[key] = value }
          }
        }
        CGImageDestinationAddImage(dest, image, details as CFDictionary)
        guard CGImageDestinationFinalize(dest) else { throw Failure("Cannot write this image.") }
      }
      guard let check = CGImageSourceCreateWithURL(url as CFURL, nil) else {
        throw Failure("Encoded image unreadable.")
      }
      // Match the source's full-size decode path. Quartz can otherwise
      // subsample the lazy JPEG at draw time and compare unrelated pixels.
      let decoded = try bitmap(check, 0, max(image.width, image.height))
      guard decoded.width == image.width, decoded.height == image.height,
        !alpha || ![CGImageAlphaInfo.none, .noneSkipFirst, .noneSkipLast].contains(decoded.alphaInfo)
      else { throw Failure("Image or transparency check failed.") }
      if privateCopy { try verifyImageMetadata(check, index: 0) }
      return decoded
    }

    var decoded = try encode(url, quality: q)
    var analysis = ""
    if quality == .smart && ext != "png" {
      let reference = try sample(image)
      var score = try samplePSNR(reference, decoded, alpha: alpha)
      let goal = graphic ? 38.0 : 34.0
      let size = try fileSize(url)
      // Compare at most one extra encode, always from the same source. Leave
      // the measured cap search in run() in charge if the first try is over.
      if attempt == 0 && (limit == 0 || size <= limit) && (score < goal || score > goal + 3) {
        let nextQ = score < goal ? 0.93 : q - 0.1
        let trial = directory.appendingPathComponent("trial." + ext)
        defer { try? FileManager.default.removeItem(at: trial) }
        let alternate = try encode(trial, quality: nextQ)
        let altSize = try fileSize(trial)
        let altScore = try samplePSNR(reference, alternate, alpha: alpha)
        let better = score < goal ? altScore > score : (altScore >= goal && altSize < size)
        if better && (limit == 0 || altSize <= limit) {
          try FileManager.default.removeItem(at: url)
          try FileManager.default.moveItem(at: trial, to: url)
          decoded = alternate
          score = altScore
        }
      }
      analysis = score.isFinite ? String(format: " · Sample PSNR %.1f dB", score) : " · Sample matches"
      if score < goal { analysis += " · Check detail" }
    }
    try preview(decoded)
    let kind = graphic ? " · Graphic" : ""
    try detail("\(image.width) × \(image.height) · \(ext.uppercased())" + kind + analysis)
    return ext
  }

  func verifyImageMetadata(_ image: CGImageSource, index: Int) throws {
    guard let tags = CGImageSourceCopyPropertiesAtIndex(image, index, nil) as? [CFString: Any],
      tags[kCGImagePropertyGPSDictionary] == nil,
      tags[kCGImagePropertyIPTCDictionary] == nil,
      (tags[kCGImagePropertyTIFFDictionary] as? [CFString: Any])?[kCGImagePropertyTIFFArtist] == nil
    else { throw Failure("Cannot verify image metadata removal.") }
  }

  func pdf() throws -> String {
    guard let doc = PDFDocument(url: input), !doc.isEncrypted, doc.pageCount > 0,
      let root = doc.documentRef?.catalog
    else { throw Failure("Locked or unreadable PDF.") }
    var field: CGPDFObjectRef?
    for key in ["AcroForm", "Perms", "Collection", "OpenAction"] {
      if CGPDFDictionaryGetObject(root, key, &field) {
        throw Failure("Interactive or signed PDF. Original kept.")
      }
    }
    let url = output("pdf")
    // Apply an in-memory Quartz image filter. Rendering each page as a
    // bitmap would destroy selectable text and vector graphics.
    let settings: [String: Any] = [
      "ImageCompression": "ImageJPEGCompress",
      "Compression Quality": max(0.35, quality.image - Double(attempt) * 0.10),
      "ImageScaleSettings": [
        "ImageResolution": max(
          80, (quality == .high ? 300 : (quality.aggressiveEncoding ? 110 : 180)) - Int(attempt * 30)),
        "ImageScaleInterpolate": true, "ImageSizeMin": 0,
      ] as [String: Any],
    ]
    guard
      let filter = QuartzFilter(properties: [
        "FilterType": 1, "Name": "RustyClipper",
        "FilterData": ["ColorSettings": ["ImageSettings": settings]],
      ])
    else { throw Failure("PDF image compression unavailable.") }
    var options: [PDFDocumentWriteOption: Any] = [.init(rawValue: "QuartzFilter"): filter]
    if flag("ocr") { options[.saveTextFromOCROption] = true }
    if privateCopy {
      var attributes = doc.documentAttributes ?? [:]
      attributes.removeValue(forKey: PDFDocumentAttribute.authorAttribute)
      attributes.removeValue(forKey: PDFDocumentAttribute.creatorAttribute)
      doc.documentAttributes = attributes
    }
    guard doc.write(to: url, withOptions: options),
      let check = PDFDocument(url: url), check.pageCount == doc.pageCount
    else { throw Failure("Couldn't write this PDF.") }
    if privateCopy {
      let author = check.documentAttributes?[PDFDocumentAttribute.authorAttribute] as? String
      guard author?.isEmpty ?? true else { throw Failure("PDF author still present.") }
      if let outputRoot = check.documentRef?.catalog,
        CGPDFDictionaryGetObject(outputRoot, "Metadata", &field)
      {
        throw Failure("Embedded PDF metadata remains. Original kept.")
      }
    }
    for index in 0..<doc.pageCount {
      progress(20 + index * 75 / doc.pageCount)
      try autoreleasepool {
        guard let a = doc.page(at: index), let b = check.page(at: index),
          a.string == b.string || (flag("ocr") && (a.string ?? "").isEmpty),
          a.rotation == b.rotation,
          a.bounds(for: .mediaBox) == b.bounds(for: .mediaBox),
          a.bounds(for: .cropBox) == b.bounds(for: .cropBox),
          a.annotations.count == b.annotations.count,
          zip(a.annotations, b.annotations).allSatisfy({ original, copy in
            original.type == copy.type && original.bounds == copy.bounds
              && original.contents == copy.contents && original.url == copy.url
              && (original.action as? PDFActionURL)?.url == (copy.action as? PDFActionURL)?.url
              && original.destination?.point == copy.destination?.point
              && original.destination?.page?.pageRef?.pageNumber
                == copy.destination?.page?.pageRef?.pageNumber
          })
        else { throw Failure("PDF verification failed. Original kept.") }
      }
    }
    if let cover = check.page(at: 0)?.thumbnail(of: NSSize(width: 160, height: 160), for: .cropBox)
      .cgImage(forProposedRect: nil, context: nil, hints: nil)
    {
      try preview(cover)
    }
    try detail("\(doc.pageCount) pages" + (flag("ocr") ? " · OCR requested" : ""))
    return "pdf"
  }

  func displaySize(_ track: AVAssetTrack) async throws -> CGSize {
    let bounds = try await track.load(.naturalSize)
    let matrix = try await track.load(.preferredTransform)
    let result = CGRect(origin: .zero, size: bounds).applying(matrix).standardized
    guard result.width > 0 && result.height > 0 else {
      throw Failure("Video dimensions unavailable.")
    }
    return result.size
  }

  // AVAssetExportPresetAppleM4A offers no explicit bitrate knob. For
  // budgeted audio, stream bounded PCM chunks into Apple's AAC encoder.
  func audio(_ output: URL, start: Double, end: Double) throws {
    let file = try AVAudioFile(forReading: input)
    let format = file.processingFormat
    let channels = Int(format.channelCount)
    guard (1...2).contains(channels), (8000...96000).contains(format.sampleRate),
      start < 1e8, end < 1e8
    else { throw Failure("Unsupported audio channel layout or sample rate.") }
    let first = min(file.length, Int64(start * format.sampleRate))
    let last = min(file.length, Int64(end * format.sampleRate))
    guard last > first else { throw Failure("No audio within trim range.") }
    let ceiling = (quality == .high ? 128000 : (quality.aggressiveEncoding ? 64000 : 96000)) * channels
    let budget = limit > 0 ? (Double(limit) - 56_000.0) * 7.76 / (end - start) : Double(ceiling)
    let rate = max(
      32000 * channels, Int(min(Double(ceiling), max(0.0, budget)) * pow(0.80, max(0, attempt - 1)))
    )
    let settings: [String: Any] = [
      AVFormatIDKey: kAudioFormatMPEG4AAC,
      AVSampleRateKey: format.sampleRate,
      AVNumberOfChannelsKey: channels,
      AVEncoderBitRateKey: rate,
    ]
    file.framePosition = first
    let writer = try AVAudioFile(forWriting: output, settings: settings)
    guard let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: 16384) else {
      throw Failure("Audio buffer unavailable.")
    }
    var peaks = [Float](repeating: 0, count: 32)
    var at = first
    var previous = -1
    while at < last {
      let frames = AVAudioFrameCount(min(16384, last - at))
      try file.read(into: buffer, frameCount: frames)
      guard buffer.frameLength > 0 else { throw Failure("Incomplete audio input.") }
      try writer.write(from: buffer)
      if let samples = buffer.floatChannelData?.pointee {
        for i in stride(from: 0, to: Int(buffer.frameLength), by: 32) {
          let slice = Int((at - first + Int64(i)) * 32 / (last - first))
          peaks[slice] = max(peaks[slice], min(abs(samples[i]), 1))
        }
      }
      at += Int64(buffer.frameLength)
      let percent = Int((at - first) * 95 / (last - first))
      if percent != previous {
        progress(percent)
        previous = percent
      }
    }
    writer.close()
    // A small waveform distinguishes clips without retaining sample data.
    if let ctx = CGContext(
      data: nil, width: 160, height: 160, bitsPerComponent: 8, bytesPerRow: 640,
      space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
    {
      ctx.setFillColor(red: 1, green: 0.2, blue: 0.36, alpha: 1)
      for (i, peak) in peaks.enumerated() {
        let height = max(2, Double(peak).squareRoot() * 126)
        ctx.fill(CGRect(x: Double(i * 5), y: 80 - height / 2, width: 4, height: height))
      }
      if let waveform = ctx.makeImage() { try preview(waveform) }
    }
  }

  // Estimate a comfortable per-file budget from the actual clip rather than
  // treating a particular byte count as a quality setting. The coefficients
  // are conservative heuristics, not an encoder guarantee or quality score.
  func suggestedBytes(
    _ track: AVAssetTrack, seconds: Double, withAudio: Bool, longEdge: Double
  ) async throws -> Double {
    let dimensions = try await displaySize(track)
    let scale = min(1, longEdge / max(dimensions.width, dimensions.height))
    let fps = Double(try await track.load(.nominalFrameRate))
    let rate = fps.isFinite && fps > 0 ? min(60, fps) : 30
    let pixels = dimensions.width * dimensions.height * scale * scale
    let video = max(160_000, pixels * rate * 0.055)
    let original = Double(try await track.load(.estimatedDataRate))
    let capped = original > 0 ? min(video, original) : video
    let bits = capped + (withAudio ? 96_000 : 0)
    return bits * seconds / 8 * 1.04 + 4096
  }

  func suggestedSize(_ bytes: Double) -> String {
    if bytes < 1_000_000 { return String(format: "%.0f KB", ceil(bytes / 1_000)) }
    return String(format: "%.0f MB", ceil(bytes / 1_000_000))
  }

  func videoAlreadyFits() throws -> Bool {
    guard limit > 0, !privateCopy, !flag("compatible"), !flag("mute"),
      number("start") == 0, number("end") == 0, number("max_edge") == 0
    else { return false }
    return try fileSize(input) <= limit
  }

  func video(audioOnly: Bool) async throws -> String {
    let asset = AVURLAsset(url: input)
    let tracks: [AVAssetTrack]
    do { tracks = try await asset.load(.tracks) } catch {
      throw Failure("Container or codec unavailable on this Mac.")
    }
    let videos = tracks.filter { $0.mediaType == .video }
    let audio = tracks.filter { $0.mediaType == .audio }
    let duration = try await asset.load(.duration).seconds
    guard duration.isFinite, duration > 0, audio.count <= 1,
      tracks.allSatisfy({ [.video, .audio, .metadata, .timecode].contains($0.mediaType) })
    else { throw Failure("Unsupported tracks. Original kept.") }
    if audioOnly {
      guard videos.isEmpty, audio.count == 1 else {
        throw Failure("Expected a single audio track.")
      }
    } else {
      guard videos.count == 1, let track = videos.first else {
        throw Failure("Video codec or container unavailable on this Mac.")
      }
      let characteristics = try await track.load(.mediaCharacteristics)
      guard !characteristics.contains(.containsHDRVideo),
        !characteristics.contains(.containsAlphaChannel)
      else { throw Failure("HDR or transparent video. Original kept.") }
    }
    let start = max(0, number("start"))
    let end = number("end") > 0 ? min(duration, number("end")) : duration
    guard end > start else { throw Failure("Trim starts after the end.") }
    let range = CMTimeRange(
      start: CMTime(seconds: start, preferredTimescale: 600),
      end: CMTime(seconds: end, preferredTimescale: 600))
    let mute = flag("mute") && !audioOnly
    let canResize = flag("allow_resize")
    let resize = number("max_edge")
    let keepable = try videoAlreadyFits()
    var suggested = 0.0
    var risk = ""
    if !audioOnly && (quality == .smart || quality == .aggressive) && limit > 0 {
      let edge = resize > 0 ? resize : (canResize ? 1920 : Double.infinity)
      suggested = try await suggestedBytes(
        videos[0], seconds: end - start, withAudio: !mute && !audio.isEmpty, longEdge: edge)
      if !keepable && Double(limit) < suggested {
        risk = "Detail risk · Try ~" + suggestedSize(suggested)
        // Allow Smart to trade resolution for bitrate only when explicitly
        // enabled. At extreme caps, avoid spending minutes on a ruined export.
        let floor = canResize
          ? try await suggestedBytes(videos[0], seconds: end - start,
              withAudio: !mute && !audio.isEmpty, longEdge: min(edge, 640))
          : suggested
        if quality == .smart && Double(limit) < floor * 0.25 {
          throw Failure("Quality risk · Try ~" + suggestedSize(suggested) + " or trim")
        }
      }
    }
    var source: AVAsset = asset
    if !audioOnly && (mute || privateCopy) {
      let comp = AVMutableComposition()
      for track in videos + (mute ? [] : audio) {
        guard
          let dst = comp.addMutableTrack(
            withMediaType: track.mediaType, preferredTrackID: kCMPersistentTrackID_Invalid)
        else { throw Failure("Could not prepare tracks.") }
        let interval = CMTimeRangeGetIntersection(
          try await track.load(.timeRange), otherRange: range)
        try dst.insertTimeRange(
          interval, of: track, at: CMTimeSubtract(interval.start, range.start))
        dst.preferredTransform = try await track.load(.preferredTransform)
      }
      source = comp
    }
    let ext = audioOnly ? "m4a" : "mp4"
    let url = output(ext)
    let type: AVFileType = audioOnly ? .m4a : .mp4
    let steps = [
      AVAssetExportPresetHighestQuality, AVAssetExportPreset1920x1080, AVAssetExportPreset1280x720,
      AVAssetExportPreset960x540, AVAssetExportPreset640x480, AVAssetExportPresetLowQuality,
    ]
    var index = steps.firstIndex(of: quality.video) ?? 1
    if quality == .smart && (!canResize || limit == 0 || keepable) && resize == 0 && !audioOnly {
      let dimensions = try await displaySize(videos[0])
      if max(dimensions.width, dimensions.height) > 1920 || min(dimensions.width, dimensions.height) > 1080 {
        index = 0
      }
    }
    if resize > 0 && !audioOnly {
      guard resize >= 640 else { throw Failure("Use 640 px or larger for video.") }
      index = max(index, resize >= 1920 ? 1 : resize >= 1280 ? 2 : resize >= 960 ? 3 : 4)
    }
    if canResize {
      if !risk.isEmpty {
        if Double(limit) < suggested * 0.35 { index = max(index, 3) }
        else if Double(limit) < suggested * 0.65 { index = max(index, 2) }
      }
      index = min(steps.count - 1, index + Int(attempt))
    }
    if audioOnly && (quality == .aggressive || (limit > 0 && attempt > 0)) {
      try self.audio(url, start: start, end: end)
    } else {
      guard
        let exporter = AVAssetExportSession(
          asset: source, presetName: audioOnly ? AVAssetExportPresetAppleM4A : steps[index]),
        exporter.supportedFileTypes.contains(type)
      else { throw Failure("Export unavailable for this media.") }
      if source === asset { exporter.timeRange = range }
      if privateCopy { exporter.metadata = [] }
      if limit > 0 && limit < (1 << 40) && !(keepable && quality == .smart) {
        exporter.fileLengthLimit = limit
      }
      exporter.shouldOptimizeForNetworkUse = true
      exporter.directoryForTemporaryFiles = directory
      let monitor = Task {
        for await state in exporter.states(updateInterval: 0.25) {
          if case .exporting(let p) = state { progress(Int(95 * p.fractionCompleted)) }
        }
      }
      defer { monitor.cancel() }
      do {
        try await exporter.export(to: url, as: type)
      } catch {
        if !risk.isEmpty { throw Failure(risk + " or trim") }
        throw error
      }
    }
    let encoded = AVURLAsset(url: url)
    let length = try await encoded.load(.duration).seconds
    let finalAudio = try await encoded.loadTracks(withMediaType: .audio)
    let finalVideo = try await encoded.loadTracks(withMediaType: .video)
    guard abs(length - (end - start)) < 0.25, finalVideo.count == videos.count,
      finalAudio.count == (mute ? 0 : audio.count)
    else { throw Failure("Audio or duration verification failed.") }
    if privateCopy {
      let meta = try await encoded.load(.metadata)
      if meta.contains(where: { item in
        let id = item.identifier?.rawValue.lowercased() ?? ""
        return ["location", "author", "artist", "gps"].contains(where: id.contains)
      }) {
        throw Failure("Cannot verify metadata removal.")
      }
    }
    var details = String(format: "%.1fs", length)
    for audioTrack in finalAudio {
      let formats = try await audioTrack.load(.formatDescriptions)
      if flag("compatible")
        && formats.first.map({ CMFormatDescriptionGetMediaSubType($0) }) != kAudioFormatMPEG4AAC
      {
        throw Failure("AAC audio export unavailable.")
      }
      let audioTime = try await audioTrack.load(.timeRange)
      let originalTime = try await audio[0].load(.timeRange)
      let expected = CMTimeRangeGetIntersection(originalTime, otherRange: range)
      guard abs(audioTime.duration.seconds - expected.duration.seconds) < 0.25,
        abs(audioTime.start.seconds - max(0, expected.start.seconds - start)) < 0.25
      else { throw Failure("Audio timing changed. Original kept.") }
    }
    if let track = finalVideo.first {
      let dimensions = try await displaySize(track)
      let originalSize = try await displaySize(videos[0])
      let difference =
        (dimensions.width / dimensions.height) / (originalSize.width / originalSize.height)
      guard abs(difference - 1) < 0.025 else {
        throw Failure("Video aspect ratio changed. Original kept.")
      }
      if resize > 0 && max(dimensions.width, dimensions.height) > resize {
        throw Failure("Video exceeds requested dimensions.")
      }
      let desc = try await track.load(.formatDescriptions)
      if flag("compatible")
        && desc.first.map({ CMFormatDescriptionGetMediaSubType($0) }) != kCMVideoCodecType_H264
      {
        throw Failure("H.264 export not available.")
      }
      details += " · \(Int(dimensions.width)) × \(Int(dimensions.height))"
      let generator = AVAssetImageGenerator(asset: encoded)
      generator.appliesPreferredTrackTransform = true
      generator.maximumSize = CGSize(width: 160, height: 160)
      if let frame = try? await generator.image(
        at: CMTime(seconds: length * 0.25, preferredTimescale: 600))
      {
        try preview(frame.image)
      }
    }
    if (quality == .smart || quality == .aggressive) && length > 0 {
      let bytes = try fileSize(url)
      details += String(format: " · %.0f kbps", Double(bytes) * 8 / length / 1000)
      if !audioOnly && limit > 0 && bytes > limit && !keepable && (!canResize || attempt >= 5) {
        let size = suggestedSize(max(suggested, Double(bytes)))
        throw Failure("Over limit · Try ~" + size + " or trim")
      }
      if !risk.isEmpty { details = risk + " · " + details }
    }
    try detail(details + (mute ? " · Muted" : ""))
    return ext
  }

  mutating func run() async throws -> String {
    // Lossless PNG optimization and unchanged-file handling live in the Rust
    // host. An unexpected request here must never fall through to a lossy codec.
    guard quality != .lossless else {
      throw Failure("No lossless export for this format. Original kept.")
    }
    let kind = input.pathExtension.lowercased()
    let movie = ["mp4", "mov", "m4v", "mkv", "webm"].contains(kind)
    let audio = ["wav", "mp3", "flac", "m4a", "aac", "aif", "aiff", "caf"].contains(kind)
    // Video export presets are discrete. For images and PDFs, find a
    // passing interval, then raise quality inside it while measuring
    // actual bytes on disk. Every candidate starts from the source.
    let fits = (movie && quality == .smart) ? try videoAlreadyFits() : false
    let tries =
      limit == 0 || fits || (movie && !flag("allow_resize")) || (audio && limit < 65536)
      ? 1 : (audio ? 3 : 6)
    var lower = 0.0
    var upper: Double?
    let best = directory.appendingPathComponent("fit.best")
    let bestPreview = directory.appendingPathComponent("fit.preview")
    let bestDetails = directory.appendingPathComponent("fit.details")
    let thumbnail = directory.appendingPathComponent("preview.rgba")
    let details = directory.appendingPathComponent("details")
    let fs = FileManager.default
    var accepted: String?
    let refinements = (movie || audio || flag("ocr") || tries == 1) ? 0 : 3
    var budget = tries
    for step in 0..<(tries + refinements) {
      if step >= budget { break }
      attempt = upper.map { (lower + $0) * 0.5 } ?? Double(step)
      let ext: String
      if movie || audio {
        ext = try await video(audioOnly: audio)
      } else if kind == "pdf" {
        ext = try autoreleasepool { try pdf() }
      } else {
        ext = try autoreleasepool { try image() }
      }
      let candidate = output(ext)
      let size = try fileSize(candidate)
      guard size > 0 else { throw Failure("Encoded file was empty.") }
      if limit == 0 || size <= limit {
        if step == 0 || refinements == 0 || Double(size) >= Double(limit) * 0.985 { return ext }
        if upper == nil { budget = step + 1 + refinements }
        upper = attempt
        // Preserve the most faithful verified candidate and its own
        // preview, even if the final midpoint is just over the cap.
        for (from, to) in [(candidate, best), (thumbnail, bestPreview), (details, bestDetails)] {
          if fs.fileExists(atPath: to.path) { try fs.removeItem(at: to) }
          if fs.fileExists(atPath: from.path) { try fs.moveItem(at: from, to: to) }
        }
        accepted = ext
      } else {
        lower = attempt
        if step == tries - 1 && upper == nil {
          // The caller decides if the unchanged source is an
          // acceptable option. It never publishes an oversize file.
          return ext
        }
        try fs.removeItem(at: candidate)
      }
    }
    guard let ext = accepted else { throw Failure("Cannot fit within this limit.") }
    for (from, to) in [(best, output(ext)), (bestPreview, thumbnail), (bestDetails, details)] {
      if fs.fileExists(atPath: from.path) {
        if fs.fileExists(atPath: to.path) { try fs.removeItem(at: to) }
        try fs.moveItem(at: from, to: to)
      }
    }
    return ext
  }

  static func main() async {
    let args = CommandLine.arguments
    do {
      guard args.count == 4, let quality = Quality(rawValue: args[3]) else { exit(2) }
      let dir = URL(fileURLWithPath: args[2], isDirectory: true)
      let config = dir.appendingPathComponent("recipe.json")
      var options: [String: Any] = [:]
      if FileManager.default.fileExists(atPath: config.path) {
        guard
          let parsed = try JSONSerialization.jsonObject(with: Data(contentsOf: config))
            as? [String: Any]
        else { throw Failure("Could not load export settings.") }
        options = parsed
      }
      var job = MediaWorker(
        input: URL(fileURLWithPath: args[1]), directory: dir, quality: quality, recipe: options)
      print(try await job.run())
    } catch {
      print((error as? Failure)?.message ?? "Export failed. Original kept.")
      exit(2)
    }
  }
}

#if HAS_WEBP
  func rgbaPixels(_ image: CGImage) throws -> [UInt8] {
    let w = image.width
    let h = image.height
    var pixels = [UInt8](repeating: 0, count: w * h * 4)
    try pixels.withUnsafeMutableBytes { bytes in
      guard
        let ctx = CGContext(
          data: bytes.baseAddress, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 4 * w,
          space: CGColorSpace(name: CGColorSpace.sRGB)!,
          bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
      else { throw Failure("Cannot prepare WebP.") }
      ctx.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
    }
    for i in stride(from: 0, to: pixels.count, by: 4) where pixels[i + 3] > 0 && pixels[i + 3] < 255
    {
      let alpha = Int(pixels[i + 3])
      for j in i...i + 2 { pixels[j] = UInt8(clamping: Int(pixels[j]) * 255 / alpha) }
    }
    return pixels
  }

  func webpEncode(_ image: CGImage, _ quality: Double, _ url: URL) throws {
    let pixels = try rgbaPixels(image)
    let w = image.width
    let h = image.height
    var output: UnsafeMutablePointer<UInt8>?
    let count = WebPEncodeRGBA(
      pixels, Int32(w), Int32(h), Int32(w * 4), Float(quality * 100), &output)
    guard let ptr = output, count > 0 else { throw Failure("WebP encoding failed.") }
    defer { WebPFree(ptr) }
    try Data(bytes: ptr, count: count).write(to: url)
  }
#endif
