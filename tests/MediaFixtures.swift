// Generate disposable integration inputs using only system frameworks.
import AppKit
import AVFoundation
import CoreText
import UniformTypeIdentifiers

let dir = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
func url(_ name: String) -> URL { dir.appendingPathComponent(name) }

let w = 1280, h = 720
let space = CGColorSpaceCreateDeviceRGB()
var noise = [UInt8](repeating: 255, count: w*h*4)
var seed: UInt32 = 12345
for i in 0..<(w*h) {
    seed = seed &* 1664525 &+ 1013904223
    let value = UInt8(seed >> 26)
    noise[4*i] = UInt8(i % w / 8) + value
    noise[4*i+1] = UInt8(i / w / 4) + value
    noise[4*i+2] = 128 + value
}
let image = CGImage(width:w, height:h, bitsPerComponent:8, bitsPerPixel:32, bytesPerRow:w*4,
                    space:space, bitmapInfo:CGBitmapInfo(rawValue:CGImageAlphaInfo.noneSkipLast.rawValue),
                    provider:CGDataProvider(data:Data(noise) as CFData)!, decode:nil, shouldInterpolate:true,
                    intent:.defaultIntent)!
for (ext, format) in [("jpg", UTType.jpeg), ("tiff", .tiff), ("bmp", .bmp)] {
    let dest = CGImageDestinationCreateWithURL(url("Photo."+ext) as CFURL, format.identifier as CFString, 1, nil)!
    CGImageDestinationAddImage(dest, image, [kCGImageDestinationLossyCompressionQuality:1.0] as CFDictionary)
    precondition(CGImageDestinationFinalize(dest))
}
var rect = CGRect(x:0,y:0,width:640,height:420)
let pdf = CGContext(url("Book.pdf") as CFURL, mediaBox:&rect,nil)!
for number in 1...2 {
    pdf.beginPDFPage(nil)
    pdf.draw(image, in:CGRect(x:0,y:0,width:640,height:360))
    pdf.textPosition = CGPoint(x:20,y:380)
    let title = NSAttributedString(string:"BloodyClipper sample page \(number)",attributes:[.font:NSFont.systemFont(ofSize:20)])
    CTLineDraw(CTLineCreateWithAttributedString(title),pdf)
    pdf.endPDFPage()
}
pdf.closePDF()

let writer = try AVAssetWriter(outputURL:url("Recording.mov"),fileType:.mov)
let input = AVAssetWriterInput(mediaType:.video,outputSettings:[
    AVVideoCodecKey:AVVideoCodecType.proRes422,AVVideoWidthKey:w,AVVideoHeightKey:h])
let buffers = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput:input,sourcePixelBufferAttributes:[
    kCVPixelBufferWidthKey as String:w,kCVPixelBufferHeightKey as String:h,
    kCVPixelBufferPixelFormatTypeKey as String:kCVPixelFormatType_32BGRA])
writer.add(input)
guard writer.startWriting() else { print("Video unavailable",writer.error as Any); exit(1) }
writer.startSession(atSourceTime:.zero)
for f in 0..<30 {
    while !input.isReadyForMoreMediaData && writer.status == .writing { usleep(5000) }
    guard writer.status == .writing, let pool = buffers.pixelBufferPool else { print(writer.error as Any); exit(1) }
    try autoreleasepool {
        var buf: CVPixelBuffer?
        CVPixelBufferPoolCreatePixelBuffer(nil,pool,&buf)
        let b = buf!
        CVPixelBufferLockBaseAddress(b,[])
        let c = CGContext(data:CVPixelBufferGetBaseAddress(b),width:w,height:h,bitsPerComponent:8,
                          bytesPerRow:CVPixelBufferGetBytesPerRow(b),space:space,
                          bitmapInfo:CGBitmapInfo.byteOrder32Little.rawValue | CGImageAlphaInfo.premultipliedFirst.rawValue)!
        c.draw(image,in:CGRect(x:0,y:0,width:w,height:h))
        c.setFillColor(red:0.8,green:0.05,blue:0.16,alpha:1)
        c.fillEllipse(in:CGRect(x:f*20,y:300,width:100,height:100))
        CVPixelBufferUnlockBaseAddress(b,[])
        if !buffers.append(b,withPresentationTime:CMTime(value:Int64(f),timescale:30)) { throw writer.error! }
    }
}
input.markAsFinished()
let done = DispatchSemaphore(value:0)
writer.finishWriting { done.signal() }
done.wait()
guard writer.status == .completed else { print(writer.error as Any); exit(1) }
