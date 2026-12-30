//! Window movement and outbound file drags have separate owners. AppKit
//! follows a move immediately, while Rune still handles clicks and export.
use crate::{State, panel};
use objc2::{MainThreadMarker, rc::Retained};
use objc2_app_kit::{NSApplication, NSEvent, NSEventType, NSScreen, NSWindow};
use objc2_foundation::NSPoint;
use rune::{Drag, Phase, Tx, WindowEvent, WindowHandle};

const DRAG_SLOP: f64 = 3.0; // points, independent of display scale

// A hidden window may have no window number. Capture its top-right corner
// before hiding so opening a larger tray can restore both position and size.
pub struct RestorePoint {
    right: f64,
    top: f64,
}

impl RestorePoint {
    pub fn capture(handle: &WindowHandle) -> Option<Self> {
        let mtm = MainThreadMarker::new()?;
        let app = NSApplication::sharedApplication(mtm);
        let frame = app
            .windowWithWindowNumber(handle.window_number()? as isize)?
            .frame();
        let desktop = NSScreen::screens(mtm).firstObject()?.frame();
        Some(Self {
            right: frame.origin.x + frame.size.width,
            top: desktop.size.height - frame.origin.y - frame.size.height,
        })
    }

    pub fn frame(&self, size: (f32, f32)) -> Option<[f32; 4]> {
        let screens = NSScreen::screens(MainThreadMarker::new()?);
        let primary = screens.firstObject()?;
        let height = primary.frame().size.height;
        let center = (
            self.right - f64::from(panel::DROP_SIZE.0) / 2.,
            height - self.top - f64::from(panel::DROP_SIZE.1) / 2.,
        );
        let screen = (0..screens.count())
            .map(|i| screens.objectAtIndex(i))
            .find(|screen| {
                let f = screen.frame();
                (f.origin.x..f.origin.x + f.size.width).contains(&center.0)
                    && (f.origin.y..f.origin.y + f.size.height).contains(&center.1)
            })
            .unwrap_or(primary);
        let work = screen.visibleFrame();
        Some(self.fit(
            size,
            [
                work.origin.x,
                height - work.origin.y - work.size.height,
                work.size.width,
                work.size.height,
            ],
        ))
    }

    fn fit(&self, (w, h): (f32, f32), [left, top, width, height]: [f64; 4]) -> [f32; 4] {
        let x = (self.right - f64::from(w)).clamp(left, left + (width - f64::from(w)).max(0.));
        let y = self.top.clamp(top, top + (height - f64::from(h)).max(0.));
        [x as f32, y as f32, w, h]
    }
}

pub fn dock_once(handle: &WindowHandle, right: bool) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Some(primary) = NSScreen::screens(mtm).firstObject() else {
        return;
    };
    let work = primary.visibleFrame();
    let (w, h) = panel::DROP_SIZE;
    let x = work.origin.x
        + if right {
            work.size.width - f64::from(w) - 24.
        } else {
            24.
        };
    let y = primary.frame().size.height - work.origin.y - (work.size.height + f64::from(h)) / 2.;
    handle.set_logical_position((x, y));
}

struct Anchor {
    offset: NSPoint,
    down: NSPoint,
    last: NSPoint,
    moved: bool,
}

impl Anchor {
    fn new(origin: NSPoint, offset: NSPoint) -> Self {
        let down = NSPoint::new(origin.x + offset.x, origin.y + offset.y);
        Self {
            offset,
            down,
            last: down,
            moved: false,
        }
    }

    fn follow(&mut self, cursor: NSPoint) -> Option<NSPoint> {
        if !cursor.x.is_finite() || !cursor.y.is_finite() || self.last == cursor {
            return None;
        }
        if !self.moved && (cursor.x - self.down.x).hypot(cursor.y - self.down.y) < DRAG_SLOP {
            return None;
        }
        self.moved = true;
        self.last = cursor;
        Some(NSPoint::new(
            cursor.x - self.offset.x,
            cursor.y - self.offset.y,
        ))
    }
}

pub struct Grab {
    window: Retained<NSWindow>,
    anchor: Anchor,
}

impl Grab {
    fn begin(state: &State, drag: &Drag) -> Option<Self> {
        if state.headless || drag.touch() {
            return None;
        }
        let mtm = MainThreadMarker::new()?;
        let app = NSApplication::sharedApplication(mtm);
        let number = state.window.as_ref()?.window_number()? as isize;
        let window = app.windowWithWindowNumber(number)?;
        let frame = window.frame();
        // A borderless window's content and frame share an origin. Use the
        // actual press, even if the mouse moved before the handler ran.
        let offset = if let Some(event) = app.currentEvent()
            && event.windowNumber() == number
            && event.r#type() == NSEventType::LeftMouseDown
        {
            event.locationInWindow()
        } else {
            let [x, y] = drag.window_point();
            NSPoint::new(f64::from(x), frame.size.height - f64::from(y))
        };
        Some(Self {
            window,
            anchor: Anchor::new(frame.origin, offset),
        })
    }

    fn follow(&mut self) {
        // Both values are AppKit screen points. Never accumulate local deltas,
        // rescale by the receiving monitor, or replay queued mouse coordinates.
        if let Some(origin) = self.anchor.follow(NSEvent::mouseLocation()) {
            self.window.setFrameOrigin(origin);
        }
    }
}

pub fn window_event(s: &mut State, event: &WindowEvent, tx: &mut Tx) -> bool {
    let Some(grab) = &mut s.grab else {
        return false;
    };
    match event {
        WindowEvent::PointerMoved { .. } if NSEvent::pressedMouseButtons() & 1 != 0 => {
            let previous = grab.anchor.last;
            grab.follow();
            if !s.expanded && s.settings.motion && !s.liquid.reduced.get() {
                let dx = grab.anchor.last.x - previous.x;
                let dy = grab.anchor.last.y - previous.y;
                s.liquid.roll(dx as f32, dy as f32);
            }
            tx.live_only();
            true
        }
        WindowEvent::Focused(false) | WindowEvent::CloseRequested => {
            s.grab = None;
            tx.cancel_pointer();
            false
        }
        _ => false,
    }
}

pub fn move_drop(s: &mut State, drag: &mut Drag, tx: &mut Tx) {
    gesture(s, drag, tx, true)
}

pub fn move_header(s: &mut State, drag: &mut Drag, tx: &mut Tx) {
    gesture(s, drag, tx, false)
}

fn gesture(s: &mut State, drag: &mut Drag, tx: &mut Tx, drop: bool) {
    let moved = f64::from(drag.dx.hypot(drag.dy)) >= DRAG_SLOP;
    match drag.phase {
        Phase::Down => {
            drag.data = 0.;
            // Freeze the decision and selection at mouse-down. A clipboard
            // arrival mid-move cannot change a move into an attachment drag.
            s.carry.clear();
            if drop && !drag.press_mods().alt {
                s.carry = s.queue.ids(false);
            }
            s.grab = if s.carry.is_empty() {
                Grab::begin(s, drag)
            } else {
                None
            };
        }
        Phase::Move if s.grab.is_none() && moved && drag.data == 0. => {
            drag.data = 1.;
            if s.carry.is_empty() {
                // Fallback for touch and hosts without a live NSWindow.
                tx.drag_window();
            } else {
                panel::begin_export(s, tx);
            }
        }
        Phase::Up => {
            s.carry.clear();
            if let Some(mut grab) = s.grab.take()
                && !drag.cancelled()
            {
                // Include the last position even if AppKit coalesced
                // the final motion with the button release.
                grab.follow();
                if grab.anchor.moved {
                    s.liquid.pull(drag.dx.clamp(-4., 4.));
                    return;
                }
            }
            if drop && !drag.cancelled() && !moved && drag.data == 0. {
                s.expand(true, tx);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn restore_from_a_hidden_drop_fits_the_whole_tray() {
        let work = [0., 32., 1920., 1048.];
        let tray = (458., 304.);
        let right = RestorePoint {
            right: 1896.,
            top: 476.,
        };
        assert_eq!(right.fit(tray, work), [1438., 476., 458., 304.]);
        assert_eq!(right.fit(panel::DROP_SIZE, work), [1820., 476., 76., 76.]);
        let left = RestorePoint {
            right: 100.,
            top: 960.,
        };
        assert_eq!(left.fit(tray, work), [0., 776., 458., 304.]);
        let secondary = RestorePoint {
            right: -24.,
            top: -850.,
        };
        assert_eq!(
            secondary.fit(tray, [-1440., -780., 1440., 780.]),
            [-482., -780., 458., 304.]
        );
        assert_eq!(secondary.fit(tray, work), [0., 32., 458., 304.]);
    }

    fn drop_runtime(scale: f32) -> Runtime<State> {
        let mut rt = Runtime::new(
            State::default(),
            panel::view,
            panel::DROP_SIZE,
            Env::new(true, scale),
        );
        rt.frame(0.);
        rt.pointer_down(28., 40.);
        rt.frame(0.);
        rt
    }

    #[test]
    fn fallback_hands_off_once_and_does_not_open_on_return() {
        for scale in [1., 2.] {
            let mut rt = drop_runtime(scale);
            rt.pointer_move(29., 41.);
            rt.frame(0.016);
            assert!(rt.take_titlebar_action().is_none());
            rt.pointer_move(32., 40.);
            rt.frame(0.016);
            assert!(rt.take_titlebar_action().is_some());
            rt.pointer_move(50., 40.);
            rt.frame(0.016);
            assert!(rt.take_titlebar_action().is_none());
            rt.pointer_up(28., 40.);
            rt.frame(0.016);
            assert!(!rt.state.expanded);
        }
    }

    #[test]
    fn small_pointer_jitter_still_opens_the_tray() {
        let mut rt = drop_runtime(2.);
        rt.pointer_move(29., 41.);
        rt.pointer_up(29., 41.);
        rt.frame(0.016);
        assert!(rt.state.expanded);
        assert!(rt.take_titlebar_action().is_none());
    }

    #[test]
    fn tracking_keeps_the_exact_click_offset_across_reversals_and_displays() {
        for offset in [NSPoint::new(6.5, 68.), NSPoint::new(42., 27.5)] {
            let mut anchor = Anchor::new(NSPoint::new(800., 420.), offset);
            // Include the entire distance from mouse-down, even the first
            // points inside the click threshold.
            assert!(
                anchor
                    .follow(NSPoint::new(anchor.down.x + 2., anchor.down.y))
                    .is_none()
            );
            for cursor in [
                NSPoint::new(anchor.down.x + 3., anchor.down.y),
                NSPoint::new(1240., 740.5),
                NSPoint::new(-112., -96.),
                NSPoint::new(0., 0.),
                anchor.down,
            ] {
                let origin = anchor.follow(cursor).unwrap();
                assert_eq!(origin.x + offset.x, cursor.x);
                assert_eq!(origin.y + offset.y, cursor.y);
                assert!(anchor.follow(cursor).is_none());
            }
            assert!(anchor.moved);
        }
    }

    #[test]
    fn invalid_coordinates_do_not_poison_the_next_sample() {
        let mut anchor = Anchor::new(NSPoint::new(5., 5.), NSPoint::new(11., 19.));
        assert!(anchor.follow(NSPoint::new(f64::NAN, 30.)).is_none());
        assert_eq!(
            anchor.follow(NSPoint::new(100., 100.)),
            Some(NSPoint::new(89., 81.))
        );
        assert!(anchor.follow(NSPoint::new(100., f64::INFINITY)).is_none());
        assert_eq!(
            anchor.follow(NSPoint::new(100., 99.5)),
            Some(NSPoint::new(89., 80.5))
        );
    }
}
