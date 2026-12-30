//! The empty tray has its own surface so hovering never moves the window
//! controls or restarts the animation of the floating icon.
use super::{FPS, Pixels, Spring, folded};
use rune::Tx;
use std::time::Duration;

const WIDTH: usize = 144;
const HEIGHT: usize = 76;
const SCALE: usize = 2;
const STRIDE: usize = WIDTH * SCALE;
const FLOOR: f32 = 64.;
const IMPACT: f32 = 0.32;
const END: f32 = IMPACT + 0.86;

fn ease(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

#[derive(Default)]
struct Motion {
    active: bool,
    start: Option<f64>,
    last: Option<f64>,
    lift: Spring,
    tilt: Spring,
}

impl Spring {
    fn follow(&mut self, target: f32, dt: f32) {
        self.position -= target;
        self.step(dt, 16., 11.);
        if self.settled() {
            *self = Self::default();
        }
        self.position += target;
    }
}

impl Motion {
    // One splash per entry. A fast pass still finishes its arc, and moving
    // back across the boundary mid-flight never snaps it back to frame zero.
    fn advance(&mut self, now: f64, active: bool, pointer: f32) -> Option<f32> {
        if active && !self.active && self.start.is_none() {
            self.start = Some(now);
        }
        self.active = active;
        let lift = if active { 1. } else { 0. };
        let tilt = pointer * lift;
        if self.start.is_none()
            && self.lift.position == lift
            && self.tilt.position == tilt
            && self.lift.velocity == 0.
            && self.tilt.velocity == 0.
        {
            self.last = None;
            return None;
        }
        let dt = if let Some(last) = self.last {
            if (now * FPS).round() == (last * FPS).round() {
                return None;
            }
            (now - last).max(0.) as f32
        } else {
            0.
        };
        self.last = Some(now);
        self.lift.follow(lift, dt);
        self.tilt.follow(tilt, dt);
        let t = self.start.map_or(END, |start| (now - start).max(0.) as f32);
        if t >= END {
            self.start = None;
        }
        Some(t)
    }
}

pub struct DropZone {
    pub over: bool,
    pub pointer: f32,
    pub pixels: Pixels,
    motion: Motion,
    spare: Vec<u8>,
}

impl Default for DropZone {
    fn default() -> Self {
        let mut data = vec![0; STRIDE * HEIGHT * SCALE * 4];
        draw(&mut data, END, 0., 0.);
        Self {
            over: false,
            pointer: 0.,
            pixels: Pixels::from_rgba(STRIDE as u32, (HEIGHT * SCALE) as u32, data),
            motion: Motion::default(),
            spare: Vec::new(),
        }
    }
}

impl DropZone {
    pub const SIZE: (f32, f32) = (WIDTH as f32, HEIGHT as f32);

    pub fn tick(&mut self, now: f64, tx: &mut Tx, enabled: bool, dragging: bool) -> bool {
        let t = if enabled {
            let frame = self
                .motion
                .advance(now, self.over || dragging, self.pointer);
            if self.motion.last.is_some() {
                tx.wake_after(Duration::ZERO);
            }
            let Some(t) = frame else { return false };
            t
        } else {
            if self.motion.last.is_none() && !self.motion.active {
                return false;
            }
            self.motion = Motion::default();
            END
        };
        let mut data = std::mem::take(&mut self.spare);
        data.resize(STRIDE * HEIGHT * SCALE * 4, 0);
        data.fill(0);
        draw(
            &mut data,
            t,
            self.motion.lift.position,
            self.motion.tilt.position,
        );
        self.spare = self
            .pixels
            .replace(STRIDE as u32, (HEIGHT * SCALE) as u32, data);
        true
    }
}

fn draw(data: &mut [u8], t: f32, lift: f32, tilt: f32) {
    let age = t - IMPACT;
    let flight = ease(t / 0.15);
    let fall = ((t - 0.15) / (IMPACT - 0.15)).clamp(0., 1.).powi(2);
    let rise = if age < 0. {
        (7.5 * flight + 3. * lift) * (1. - fall) - 5.2 * fall
    } else {
        let rebound = (age - 0.055).max(0.);
        let swing = (-8. * rebound).exp() * (18. * rebound).cos();
        3. * lift - (5.2 + 3. * lift) * swing
    };
    let squash = ease(age / 0.055) * (1. - ease((age - 0.055) / 0.11));
    let neck =
        (age.max(0.) * 29.).sin() * (-7. * age.max(0.)).exp() * (1. - ease((age - 0.56) / 0.20));
    let stretch = 0.115 * fall * (1. - ease(age / 0.04)) - 0.32 * squash - 0.10 * neck;
    let x = WIDTH as f32 * 0.5 + 4. * tilt;
    let scale = SCALE as f32;
    pool(data, x, age, squash, rise);

    // Flecks of paper spring away as the two panels meet.
    for (dx, diameter, life, delay) in [
        (-42., 6.3, 0.42, 0.),
        (47., 5.4, 0.38, 0.015),
        (-59., 3.4, 0.31, 0.035),
        (33., 3.6, 0.48, 0.028),
        (-26., 3., 0.5, 0.01),
        (60., 2.8, 0.27, 0.045),
    ] {
        let u = (age - delay) / life;
        if !(0.0..1.0).contains(&u) {
            continue;
        }
        let d = diameter * (1. - ease((u - 0.76) / 0.24));
        if d < 0.45 {
            continue;
        }
        let px = x + dx * (0.26 + 0.74 * u);
        let py = FLOOR - 640. * life * life * u * (1. - u);
        for row in
            ((py - d) * scale).max(0.) as usize..(((py + d) * scale) as usize).min(HEIGHT * SCALE)
        {
            for col in
                ((px - d) * scale).max(0.) as usize..(((px + d) * scale) as usize).min(STRIDE)
            {
                let dx = (col as f32 + 0.5) / scale - px;
                let dy = (row as f32 + 0.5) / scale - py;
                let alpha = (0.6 * d - dx.abs() - dy.abs() + 0.35).clamp(0., 1.);
                if alpha > 0. {
                    let i = (row * STRIDE + col) * 4;
                    data[i..i + 4].copy_from_slice(&[255, 119, 24, (alpha * 255.) as u8]);
                }
            }
        }
    }
    let y = FLOOR - 24.9 - 0.65 * rise + 5.5 * squash;
    folded(
        data,
        STRIDE,
        [x * scale, y * scale],
        52. * scale,
        stretch,
        tilt * 0.10 + neck * 0.04,
    );
}

// Draw thin elliptical waves with constant screen-space stroke widths.
fn pool(data: &mut [u8], x: f32, age: f32, squash: f32, rise: f32) {
    const ASPECT: f32 = 6.15;
    let echo = |delay: f32| {
        let u = ((age - delay) / 0.72).clamp(0., 1.);
        (
            12. + 54. * (1. - (1. - u).powi(2)),
            ease(u / 0.09) * (1. - ease(u)) * 0.83,
        )
    };
    let calm = 1. - ease(age / 0.1) + ease((age - 0.39) / 0.4);
    let rings = [(26., 0.56 * calm), (44., 0.22 * calm), echo(0.), echo(0.14)];
    let shadow = 0.26 - 0.015 * rise + 0.35 * squash;
    let scale = SCALE as f32;
    // The normalized radial gradient is at least 1/ASPECT. Beyond
    // this bound even the outermost wave has zero antialias coverage.
    let radius = rings
        .iter()
        .filter(|(_, opacity)| *opacity > 0.)
        .map(|(radius, _)| *radius)
        .fold(17. + 8. * squash, f32::max)
        + 1.45 * ASPECT / scale;
    let x0 = ((x - radius) * scale).max(0.) as usize;
    let x1 = STRIDE.min(((x + radius) * scale).ceil() as usize);
    let pixels = data.as_chunks_mut::<4>().0;
    for row in (FLOOR as usize - 12) * SCALE..HEIGHT * SCALE {
        let dy = ((row as f32 + 0.5) / scale - FLOOR) * ASPECT;
        let line = &mut pixels[row * STRIDE..(row + 1) * STRIDE];
        line.fill([230, 101, 23, 0]);
        if dy.abs() > radius {
            continue;
        }
        for (col, pixel) in line.iter_mut().enumerate().take(x1).skip(x0) {
            let dx = (col as f32 + 0.5) / scale - x;
            let r = (dx * dx + dy * dy).sqrt();
            let inv_grad = r / (dx * dx + dy * dy * ASPECT * ASPECT).sqrt().max(0.01);
            let mut alpha = shadow * (1. - r / (17. + 8. * squash)).max(0.).powi(2);
            for (radius, opacity) in rings {
                let distance = (r - radius).abs() * inv_grad;
                alpha = alpha.max(opacity * (1.45 - distance * scale).clamp(0., 1.));
            }
            pixel[3] = (255. * alpha) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_motion_wakes_the_surface_without_replaying_the_splash() {
        let mut m = Motion::default();
        assert!(m.advance(0., false, 0.).is_none());
        assert_eq!(m.advance(1., true, 0.), Some(0.));
        m.advance(1.15, false, 0.);
        assert!(m.advance(1.22, true, 0.25).unwrap() > 0.2);
        for i in 1..=240 {
            m.advance(1.22 + i as f64 / 120., true, 0.25);
        }
        assert!(m.last.is_none() && m.start.is_none());
        assert_eq!(m.advance(4., true, -0.5), Some(END));
        for i in 1..=60 {
            m.advance(4. + i as f64 / 60., true, -0.5);
        }
        assert_eq!(m.tilt.position, -0.5);
        for i in 1..=60 {
            m.advance(5. + i as f64 / 60., false, 0.);
        }
        assert_eq!((m.lift.position, m.tilt.position), (0., 0.));
        assert!(m.last.is_none());
        assert_eq!(m.advance(7., true, 0.), Some(0.));
    }

    #[test]
    fn the_splash_is_contained_and_has_a_visible_impact() {
        let mut image = vec![0; STRIDE * HEIGHT * SCALE * 4];
        for i in 0..=72 {
            image.fill(0);
            let tilt = if i % 2 == 0 { 1. } else { -1. };
            draw(&mut image, i as f32 / 60., 1., tilt);
            let alpha = |x: usize, y: usize| image[(y * STRIDE + x) * 4 + 3];
            for x in 0..STRIDE {
                assert_eq!(alpha(x, 0), 0);
                assert_eq!(alpha(x, HEIGHT * SCALE - 1), 0);
            }
            for y in 0..HEIGHT * SCALE {
                assert_eq!(alpha(0, y), 0);
                assert_eq!(alpha(STRIDE - 1, y), 0);
            }
            let span = (0..STRIDE)
                .filter(|&x| (0..HEIGHT * SCALE).any(|y| alpha(x, y) > 230))
                .count();
            assert!(span > 45);
            if i == 23 {
                assert!(span > 64);
            }
            if i == 32 {
                // At least one fleck is airborne beyond the page.
                assert!((0..STRIDE / 3).any(|x| (0..50 * SCALE).any(|y| alpha(x, y) > 200)));
            }
        }
    }
}
