//! Native controls and media surfaces share Rune's existing NSWindow.
use crate::State;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use rune::{AppHandle, NativeView};
use std::{
    ffi::{CString, c_char, c_void},
    path::Path,
};

unsafe extern "C" {
    fn bloodyclipper_window_buttons(parent: *mut c_void, collapse: extern "C" fn());
    fn bloodyclipper_preview(parent: *mut c_void, source: *const c_char, output: *const c_char);
    fn bloodyclipper_animated(path: *const c_char) -> bool;
}

fn hosted(attach: impl FnOnce(*mut c_void)) -> Option<NativeView> {
    let view = NativeView::new();
    let RawWindowHandle::AppKit(host) = view.window_handle().ok()?.as_raw() else {
        return None;
    };
    attach(host.ns_view.as_ptr());
    Some(view)
}

// AppKit invokes actions on the main thread. Queue the change on Rune so
// the button isn't detached in the middle of its own mouse-up handler.
thread_local! {
    static HOST: std::cell::RefCell<Option<AppHandle<State>>> = const { std::cell::RefCell::new(None) };
}

extern "C" fn minimize_to_drop() {
    HOST.with_borrow(|host| {
        if let Some(app) = host {
            app.update(State::collapse);
        }
    });
}

pub fn disconnect() {
    HOST.take();
}

pub fn buttons(app: &AppHandle<State>) -> Option<NativeView> {
    HOST.set(Some(app.clone()));
    // SAFETY: Rune owns the container NSView and attaches on the main thread.
    hosted(|view| unsafe { bloodyclipper_window_buttons(view, minimize_to_drop) })
}

pub fn preview(source: &Path, output: Option<&Path>) -> Option<NativeView> {
    let source = CString::new(source.to_str()?).ok()?;
    let output = match output {
        Some(path) => Some(CString::new(path.to_str()?).ok()?),
        None => None,
    };
    // SAFETY: Swift copies the path strings synchronously and the container
    // retains the preview. No Rust state crosses the UI thread boundary.
    hosted(|view| unsafe {
        bloodyclipper_preview(
            view,
            source.as_ptr(),
            output.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
        )
    })
}

pub fn animated(path: &Path) -> bool {
    let Some(path) = path.to_str().and_then(|p| CString::new(p).ok()) else {
        return false;
    };
    // SAFETY: the path lives for the duration of the synchronous metadata read.
    unsafe { bloodyclipper_animated(path.as_ptr()) }
}
