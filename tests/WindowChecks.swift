// Exercise the native controls without showing a window or touching the Dock.
import AppKit

@MainActor private final class TestWindow: NSWindow, NSWindowDelegate {
    var closeRequested = false
    var minimizeRequested = false

    func windowShouldClose(_ sender: NSWindow) -> Bool {
        closeRequested = true
        return false
    }

    override func miniaturize(_ sender: Any?) {
        minimizeRequested = true
    }
}

@main struct WindowChecks {
    @MainActor static var collapsed = false
    @MainActor static func main() {
        NSApplication.shared.setActivationPolicy(.prohibited)
        let window = TestWindow(
            contentRect: NSRect(x: 0, y: 0, width: 458, height: 304),
            styleMask: [.borderless, .miniaturizable], backing: .buffered, defer: true)
        window.isReleasedWhenClosed = false
        window.delegate = window
        let slot = NSView(frame: NSRect(x: 14, y: 262, width: 47, height: 30))
        window.contentView!.addSubview(slot)
        windowButtons(Unmanaged.passUnretained(slot).toOpaque()) { WindowChecks.collapsed = true }
        let group = slot.subviews[0]
        group.layoutSubtreeIfNeeded()
        let buttons = group.subviews.compactMap { $0 as? NSButton }
        precondition(buttons.count == 2)
        precondition(buttons.allSatisfy { $0.isEnabled && !$0.frame.isEmpty && group.bounds.contains($0.frame) })
        precondition(!buttons[0].frame.intersects(buttons[1].frame))
        buttons[0].performClick(nil)
        precondition(window.closeRequested && !collapsed && !window.minimizeRequested)
        buttons[1].performClick(nil)
        precondition(collapsed && !window.minimizeRequested && !window.isVisible)
        print("Native window controls passed.")
    }
}
