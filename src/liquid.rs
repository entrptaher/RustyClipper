//! A spring-loaded paper fold. No timer or texture uploads at rest.
mod zone;
pub use zone::DropZone;

use rune::{Pixels, Tx};
use std::{cell::Cell, time::Duration};

const SIDE: usize = 152;
const FPS: f64 = 60.;

// A kick changes velocity only. Feeding a sequence of events into the same
// oscillator preserves position and momentum across hover, press and release.
#[derive(Default, Clone, Copy)]
struct Spring {
    position: f32,
    velocity: f32,
}

impl Spring {
    fn kick(&mut self, impulse: f32, limit: f32) {
        self.velocity = (self.velocity + impulse).clamp(-limit, limit);
    }

    // Exact underdamped solution. A late presentation or an AppKit tracking
    // loop advances the same trajectory as several on-time display ticks.
    fn step(&mut self, dt: f32, damping: f32, frequency: f32) {
        let (sin, cos) = (frequency * dt).sin_cos();
        let decay = (-damping * dt).exp();
        let x = self.position;
        let v = self.velocity;
        let b = (v + damping * x) / frequency;
        self.position = decay * (x * cos + b * sin);
        self.velocity = decay * (v * cos - (frequency * x + damping * b) * sin);
    }

    fn settled(self) -> bool {
        self.position.abs() < 0.0009 && self.velocity.abs() < 0.016
    }
}

pub struct Liquid {
    pub pixels: Pixels,
    pub reduced: Cell<bool>,
    pub phase: f32,
    compression: Spring,
    sway: Spring,
    ripple: Spring,
    last: Option<f64>,
    spare: Vec<u8>,
}

impl Default for Liquid {
    fn default() -> Self {
        let mut liquid = Self {
            pixels: Pixels::from_rgba(SIDE as u32, SIDE as u32, render(SIDE, 0., 0.)),
            reduced: Cell::new(false),
            phase: 0.,
            compression: Spring::default(),
            sway: Spring::default(),
            ripple: Spring::default(),
            last: None,
            spare: vec![0; SIDE * SIDE * 4],
        };
        liquid.kick(0.7);
        liquid
    }
}

impl Liquid {
    pub fn roll(&mut self, dx: f32, dy: f32) {
        self.sway.kick(-0.016 * dx, 1.2);
        self.compression.kick(-0.014 * dy, 1.);
    }

    pub fn kick(&mut self, strength: f32) {
        self.compression.kick(-2.65 * strength, 3.5);
        self.sway.kick(0.54 * strength, 1.9);
        self.ripple.kick(0.42 * strength, 0.61);
    }

    pub fn pull(&mut self, dx: f32) {
        self.sway.kick(-0.35 * dx, 1.9);
        self.compression.kick(-0.8, 3.5);
    }

    fn upload(&mut self, stretch: f32, lean: f32, ripple: f32) {
        // Reuse the previous frame's storage whenever GPU ownership permits.
        let mut data = std::mem::take(&mut self.spare);
        data.resize(SIDE * SIDE * 4, 0);
        data.fill(0);
        folded(
            &mut data,
            SIDE,
            [SIDE as f32 * 0.5; 2],
            SIDE as f32,
            stretch + ripple,
            lean,
        );
        self.spare = self.pixels.replace(SIDE as u32, SIDE as u32, data);
    }

    fn at_rest(&self) -> bool {
        self.compression.settled() && self.sway.settled() && self.ripple.settled()
    }

    fn settle(&mut self) -> bool {
        self.phase = 0.;
        self.compression = Spring::default();
        self.sway = Spring::default();
        self.ripple = Spring::default();
        if self.last.take().is_none() {
            return false;
        }
        self.upload(0., 0., 0.);
        true
    }

    pub fn tick(&mut self, now: f64, tx: &mut Tx, motion: bool, busy: bool) -> bool {
        if !motion || self.reduced.get() || (!busy && self.at_rest()) {
            return self.settle();
        }
        tx.wake_after(Duration::ZERO);
        if let Some(last) = self.last {
            if (now * FPS).round() == (last * FPS).round() {
                return false;
            }
            let dt = (now - last).max(0.) as f32;
            self.compression.step(dt, 6.5, 18.);
            self.sway.step(dt, 6.2, 13.);
            self.ripple.step(dt, 8.5, 26.);
            self.phase = (self.phase + dt * 5.5) % std::f32::consts::TAU;
        }
        self.last = Some(now);
        let pulse = if busy {
            -0.23 * (0.5 - 0.5 * self.phase.cos()).powi(3)
        } else {
            0.
        };
        self.upload(
            (self.compression.position + pulse).clamp(-0.32, 0.06),
            self.sway.position.clamp(-0.105, 0.105),
            self.ripple.position.clamp(-0.018, 0.018),
        );
        true
    }
}

// The two panels meet at a pleat. Move the faces together first, then
// flatten the whole page. Keep the fold open enough to read at menu size.
fn folded(data: &mut [u8], stride: usize, [cx, cy]: [f32; 2], size: f32, stretch: f32, lean: f32) {
    static PAGE: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    let page = PAGE.get_or_init(|| {
        let png = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/fold.png"));
        let mut reader = png::Decoder::new(std::io::Cursor::new(png))
            .read_info()
            .unwrap();
        let mut rgba = vec![0; 256 * 256 * 4];
        let info = reader.next_frame(&mut rgba).unwrap();
        assert_eq!(
            (info.width, info.height, info.color_type),
            (256, 256, png::ColorType::Rgba)
        );
        rgba
    });
    let page = page.as_chunks::<4>().0;
    let h = size * (1. + stretch.clamp(-0.36, 0.06));
    let w = size * (1. - stretch * 0.16);
    let half = (0.068 + stretch * 0.14).max(0.024);
    let x0 = (cx - size * 0.56).max(0.) as usize;
    let x1 = stride.min((cx + size * 0.56).ceil() as usize);
    let y0 = (cy - h * 0.5).max(0.) as usize;
    let y1 = (data.len() / (stride * 4)).min((cy + h * 0.5).ceil() as usize);
    for y in y0..y1 {
        let v = (y as f32 + 0.5 - cy) / h;
        let d = v - 0.02;
        let src = if d.abs() <= half {
            d * 0.068 / half
        } else {
            d.signum() * (0.068 + (d.abs() - half) * 0.432 / (0.5 - half))
        };
        let sy = ((0.52 + src) * 256. - 0.5).clamp(0., 254.99);
        let fy = sy.fract();
        let row = sy as usize * 256;
        for x in x0..x1 {
            let u = (x as f32 + 0.5 - cx) / w + 0.5 + lean * v;
            if !(0.0..1.).contains(&u) {
                continue;
            }
            let sx = (u * 256. - 0.5).clamp(0., 254.99);
            let fx = sx.fract();
            // Fetch each RGBA texel once. Common transparent margins need
            // no interpolation, and partially covered edges keep all four taps.
            let offset = row + sx as usize;
            let [a, b] = [page[offset], page[offset + 1]];
            let [c, d] = [page[offset + 256], page[offset + 257]];
            if a[3] | b[3] | c[3] | d[3] == 0 {
                continue;
            }
            let rgba: [u8; 4] = std::array::from_fn(|i| {
                let top = a[i] as f32 + fx * (b[i] as f32 - a[i] as f32);
                let bot = c[i] as f32 + fx * (d[i] as f32 - c[i] as f32);
                (top + fy * (bot - top)) as u8
            });
            if rgba[3] != 0 {
                let i = (y * stride + x) * 4;
                data[i..i + 4].copy_from_slice(&rgba);
            }
        }
    }
}

pub fn render(side: usize, stretch: f32, lean: f32) -> Vec<u8> {
    let mut data = vec![0; side * side * 4];
    folded(
        &mut data,
        side,
        [side as f32 * 0.5; 2],
        side as f32,
        stretch,
        lean,
    );
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_motion_is_independent_of_event_rate() {
        let mut a = Spring::default();
        a.kick(1.9, 2.);
        let mut b = a;
        a.step(0.25, 6.2, 13.);
        for _ in 0..30 {
            b.step(1. / 120., 6.2, 13.);
        }
        assert!((a.position - b.position).abs() < 0.00001);
        assert!((a.velocity - b.velocity).abs() < 0.00001);
        let pos = a.position;
        a.kick(-1.9, 2.);
        assert_eq!(a.position, pos);
        a.step(2., 6.2, 13.);
        assert!(a.settled());
    }

    #[test]
    fn compression_closes_the_crease_at_every_icon_size() {
        for side in [44, 96, SIDE] {
            let height = |stretch| {
                render(side, stretch, 0.)
                    .chunks_exact(side * 4)
                    .filter(|row| row.as_chunks::<4>().0.iter().any(|px| px[3] > 128))
                    .count()
            };
            assert!(height(-0.25) < height(0.) * 4 / 5);
            assert!(height(-0.25) > side / 2);
        }
    }

    #[test]
    fn movement_keeps_the_silhouette_inside_the_surface() {
        for (stretch, lean) in [(0., 0.), (-0.32, 0.11), (0.09, -0.12)] {
            let frame = render(SIDE, stretch, lean);
            assert!(
                frame
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .enumerate()
                    .all(|(i, rgba)| {
                        let (x, y) = (i % SIDE, i / SIDE);
                        (x > 0 && y > 0 && x < SIDE - 1 && y < SIDE - 1) || rgba[3] == 0
                    })
            );
        }
    }
}
