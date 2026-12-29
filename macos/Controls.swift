import AppKit
import AVKit
import PDFKit
import SwiftUI

// BloodyClipper has one borderless window. Host AppKit's standard controls in
// its expanded header, leaving the floating drop free of window furniture.
@MainActor private final class WindowButtons: NSView {
    var collapse: (() -> Void)?

    override init(frame: NSRect) {
        super.init(frame: frame)
        let style: NSWindow.StyleMask = [.titled, .closable, .miniaturizable]
        for kind: NSWindow.ButtonType in [.closeButton, .miniaturizeButton] {
            guard let button = NSWindow.standardWindowButton(kind, for: style) else { continue }
            button.target = self
            button.action = kind == .closeButton ? #selector(closeTray) : #selector(minimizeTray)
            if kind == .miniaturizeButton {
                button.toolTip = "Minimize to floating drop  ⌘M"
                button.setAccessibilityLabel("Minimize to floating drop")
            }
            button.isEnabled = true
            addSubview(button)
        }
    }

    required init?(coder: NSCoder) { nil }

    override func layout() {
        super.layout()
        for (i, button) in subviews.enumerated() {
            let size = button.frame.size
            button.setFrameOrigin(NSPoint(x: 12 + CGFloat(i) * 23 - size.width/2,
                                          y: bounds.midY - size.height/2))
        }
    }

    @objc private func closeTray() {
        guard let window else { return }
        // Rune routes the delegate request to the same hide animation as ⌘W.
        if window.delegate?.windowShouldClose?(window) != false { window.close() }
    }

    @objc private func minimizeTray() { collapse?() }
}

@_cdecl("bloodyclipper_window_buttons")
@MainActor public func windowButtons(_ parent: UnsafeMutableRawPointer,
                                    _ collapse: @escaping @convention(c) () -> Void) {
    let view = Unmanaged<NSView>.fromOpaque(parent).takeUnretainedValue()
    let buttons = WindowButtons(frame: view.bounds)
    buttons.collapse = collapse
    view.addSubview(buttons)
}

private let movieKinds = ["mp4", "mov", "m4v", "webm", "mkv"]
private let audioKinds = ["m4a", "caf", "aac", "wav", "aif", "aiff", "flac", "mp3"]

@_cdecl("bloodyclipper_animated")
public func isAnimated(_ path: UnsafePointer<CChar>) -> Bool {
    let url = URL(fileURLWithPath: String(cString: path))
    guard let image = CGImageSourceCreateWithURL(url as CFURL, nil) else { return false }
    return CGImageSourceGetCount(image) > 1
}

private struct DocumentPreview: View {
    let doc: PDFDocument
    let page: Int
    @Binding var zoom: CGFloat
    @Binding var center: CGPoint
    @State private var rendered: NSImage?

    var body: some View {
        Group {
            if let rendered {
                DetailPreview(image:rendered, zoom:$zoom, center:$center)
            } else { ProgressView() }
        }.task(id:page) {
            if let sheet = doc.page(at:page) {
                rendered=sheet.thumbnail(of:NSSize(width:2048,height:2048),for:.cropBox)
            }
        }
    }
}

private struct DetailPreview: View {
    let image:NSImage
    @Binding var zoom:CGFloat
    @Binding var center:CGPoint
    @State private var original:CGPoint?

    var body:some View {
        GeometryReader { geo in
            let size = geo.size
            let scale = min(size.width / max(1,image.size.width), size.height / max(1,image.size.height)) * zoom
            let w=image.size.width * scale, h=image.size.height * scale
            let dx=max(0, w-size.width), dy=max(0, h-size.height)
            Image(nsImage:image)
                .resizable().frame(width:w,height:h)
                .position(x:size.width/2 + dx*(0.5-center.x), y:size.height/2 + dy*(0.5-center.y))
                .frame(width:size.width,height:size.height).clipped().contentShape(Rectangle())
                .gesture(DragGesture().onChanged { g in
                    if original == nil {original=center}
                    let start=original ?? center
                    center=CGPoint(x:dx==0 ? 0.5 : min(1,max(0,start.x - g.translation.width/dx)),
                                   y:dy==0 ? 0.5 : min(1,max(0,start.y - g.translation.height/dy)))
                }.onEnded { _ in original=nil })
                .onTapGesture(count:2) {zoom = zoom==1 ? 2 : 1; center=CGPoint(x:0.5,y:0.5)}
        }
    }
}

@MainActor private final class ReviewAsset {
    let url:URL
    let image:NSImage?
    let doc:PDFDocument?
    let player:AVPlayer?
    let bytes:Int
    let summary:String
    init(_ path:String) {
        let location=URL(fileURLWithPath:path)
        url=location
        let ext=location.pathExtension.lowercased()
        let values = try? location.resourceValues(forKeys:[.fileSizeKey])
        let size=values?.fileSize ?? 0
        bytes=size
        var detail=[ext.uppercased(), ByteCountFormatter.string(fromByteCount:Int64(size),countStyle:.file)]
        var bitmap:NSImage?
        var document:PDFDocument?
        var playback:AVPlayer?
        if ext=="pdf" {
            document=PDFDocument(url:location)
            if let document {detail.append("\(document.pageCount) \(document.pageCount==1 ? "page" : "pages")")}
        } else if movieKinds.contains(ext) || audioKinds.contains(ext) {
            playback=AVPlayer(url:location)
        } else if let source=CGImageSourceCreateWithURL(location as CFURL,nil),
                  let props=CGImageSourceCopyPropertiesAtIndex(source,0,nil) as? [CFString:Any],
                  let width=props[kCGImagePropertyPixelWidth] as? Int,
                  let height=props[kCGImagePropertyPixelHeight] as? Int {
            detail.append("\(width) × \(height)")
            if let cg=CGImageSourceCreateThumbnailAtIndex(source,0,[
                kCGImageSourceCreateThumbnailWithTransform:true,
                kCGImageSourceCreateThumbnailFromImageAlways:true,
                kCGImageSourceThumbnailMaxPixelSize:min(max(width,height),8192)
            ] as CFDictionary) {
                bitmap=NSImage(cgImage:cg,size:NSSize(width:cg.width,height:cg.height))
            }
        }
        doc=document
        player=playback
        image=bitmap
        summary=detail.joined(separator:"  ·  ")
    }
}

private struct Playback: NSViewRepresentable {
    let player: AVPlayer
    func makeNSView(context: Context) -> AVPlayerView {
        let view = AVPlayerView()
        view.player = player
        view.controlsStyle = .inline
        view.showsFullScreenToggleButton = false
        return view
    }
    func updateNSView(_ view: AVPlayerView, context: Context) {
        if view.player !== player { view.player = player }
    }
}


// The viewer is content in the tray. No auxiliary app, window or modal run loop.
private struct Comparison: View {
    let before: ReviewAsset
    let after: ReviewAsset?
    @State private var page = 0
    @State private var zoom: CGFloat = 1
    @State private var center = CGPoint(x: 0.5, y: 0.5)
    @State private var hearOriginal = false

    private func pane(_ asset: ReviewAsset, _ title: String) -> some View {
        VStack(spacing: 6) {
            HStack(spacing: 6) {
                Text(title).fontWeight(.semibold)
                Spacer()
                Text(asset.summary).foregroundStyle(.secondary).lineLimit(1).truncationMode(.tail)
            }.font(.caption)
            ZStack {
                Color(nsColor: .underPageBackgroundColor)
                if let image = asset.image {
                    DetailPreview(image: image, zoom: $zoom, center: $center)
                } else if let doc = asset.doc {
                    DocumentPreview(doc: doc, page: page, zoom: $zoom, center: $center)
                } else if let player = asset.player {
                    Playback(player: player)
                } else {
                    Text("Preview unavailable").foregroundStyle(.secondary)
                }
            }.clipShape(RoundedRectangle(cornerRadius: 10))
        }.frame(maxWidth: .infinity)
    }

    var body: some View {
        VStack(spacing: 8) {
            HStack(spacing: 12) {
                pane(before, "Original")
                if let after { pane(after, "Result") }
            }
            HStack(spacing: 10) {
                if let doc = before.doc {
                    let count = min(doc.pageCount, after?.doc?.pageCount ?? doc.pageCount)
                    Button { page = max(0,page-1) } label: { Image(systemName: "chevron.left") }
                        .disabled(page == 0).keyboardShortcut(.leftArrow,modifiers: [])
                    Text("\(page+1) / \(count)").monospacedDigit()
                    Button { page = min(page+1,count-1) } label: { Image(systemName: "chevron.right") }
                        .disabled(page+1 >= count).keyboardShortcut(.rightArrow,modifiers: [])
                    if let words = (after ?? before).doc?.page(at: page)?.string, !words.isEmpty {
                        Button("Copy text") {
                            NSPasteboard.general.clearContents()
                            NSPasteboard.general.setString(words, forType: .string)
                        }
                    }
                }
                if before.player != nil || after?.player != nil {
                    Button("Play") { before.player?.play(); after?.player?.play() }
                    Button("Pause") { before.player?.pause(); after?.player?.pause() }
                    Button("Restart") {
                        before.player?.seek(to: .zero)
                        after?.player?.seek(to: .zero)
                    }
                    if let after {
                        Spacer()
                        Picker("Audio",selection: $hearOriginal) {
                            Text("Original").tag(true)
                            Text("Result").tag(false)
                        }.pickerStyle(.menu).fixedSize().onChange(of: hearOriginal) { _, change in
                            before.player?.isMuted = !change
                            after.player?.isMuted = change
                        }
                    }
                } else {
                    Spacer()
                    Button("Fit") {zoom=1; center=CGPoint(x:0.5,y:0.5)}.keyboardShortcut("0",modifiers:.command)
                    Slider(value: $zoom, in: 1...8).frame(width: 90).accessibilityLabel("Zoom")
                    Text(String(format: "%.1f×", zoom)).monospacedDigit()
                }
            }.controlSize(.small)
        }.font(.callout).tint(Color(red: 0.81, green: 0.08, blue: 0.23))
        .onDisappear { before.player?.pause(); after?.player?.pause() }
    }
}

@_cdecl("bloodyclipper_preview")
@MainActor public func preview(_ parent: UnsafeMutableRawPointer, _ source: UnsafePointer<CChar>,
                               _ result: UnsafePointer<CChar>?) {
    let view = Unmanaged<NSView>.fromOpaque(parent).takeUnretainedValue()
    let before = ReviewAsset(String(cString: source))
    let after = result.map { ReviewAsset(String(cString: $0)) }
    before.player?.isMuted = after?.player != nil
    let host = NSHostingView(rootView: Comparison(before: before, after: after))
    host.sizingOptions = []
    view.addSubview(host)
}
