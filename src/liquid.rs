//! A damped, deformable liquid surface. No timer or texture uploads at rest.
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
            pixels: Pixels::from_rgba(SIDE as u32, SIDE as u32, render(SIDE, 0., 0., 0.)),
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
        shade(&mut data, SIDE, stretch, lean, ripple);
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
        let pulse = if busy { self.phase.sin() * 0.037 } else { 0. };
        self.upload(
            (self.compression.position + pulse).clamp(-0.135, 0.09),
            self.sway.position.clamp(-0.105, 0.105),
            self.ripple.position.clamp(-0.018, 0.018),
        );
        true
    }
}

// Circular bulb with a neck that tapers to a point. Both the deformation
// and its derivative vanish where the neck joins the bulb.
fn profile(y: f32, ripple: f32) -> f32 {
    if y < 0.603 {
        let t = ((y - 0.063) / 0.54).clamp(0., 1.);
        let waist = t * (1. - t) * 4.;
        0.345 * (t.powf(1.27) * std::f32::consts::FRAC_PI_2).sin()
            + ripple * (t * 9.).sin() * waist * waist
    } else {
        (0.345_f32.powi(2) - (y - 0.603).powi(2)).max(0.).sqrt()
    }
}

pub fn render(side: usize, stretch: f32, lean: f32, ripple: f32) -> Vec<u8> {
    let mut data = vec![0; side * side * 4];
    shade(&mut data, side, stretch, lean, ripple);
    data
}

fn shade(data: &mut [u8], side: usize, stretch: f32, lean: f32, ripple: f32) {
    let n = side as f32;
    shade_at(
        data,
        side,
        [n * 0.5, n * 0.57],
        n,
        Surface {
            stretch,
            lean,
            ripple,
            ..Default::default()
        },
    );
}

#[derive(Default)]
struct Surface {
    stretch: f32,
    lean: f32,
    ripple: f32,
    light: f32,
    round: bool,
    squash: f32,
}

// The tray illustration, splash beads and floating icon share the same
// surface normals and lighting. Position the center of deformation in pixels.
fn shade_at(data: &mut [u8], stride: usize, [cx, cy]: [f32; 2], n: f32, surface: Surface) {
    let Surface {
        stretch,
        lean,
        ripple,
        light,
        round,
        squash,
    } = surface;
    let height = 1. + stretch;
    let profile = |y: f32| {
        if round {
            (0.25 - (y - 0.57).powi(2)).max(0.).sqrt()
        } else if squash > 0. {
            // Draw the tip into the body at impact. The oval spans the
            // same vertical extent as the resting drop (0.063 to 0.948).
            let oval = 0.326 * (1. - ((y - 0.5055) / 0.4425).powi(2)).max(0.).sqrt();
            profile(y, ripple) * (1. - squash) + oval * squash
        } else {
            profile(y, ripple)
        }
    };
    // Conserve volume through a vertical squeeze.
    let width = height.sqrt().recip();
    let start = (cy - 0.51 * n * height - 1.) as usize;
    let end = ((cy + 0.51 * n * height + 1.) as usize).min(data.len() / (stride * 4));
    for row in start..end {
        let y = (row as f32 + 0.5 - cy) / (n * height) + 0.57;
        let radius = width * profile(y);
        if radius <= 0. {
            continue;
        }
        let center = cx / n + lean * (0.7 - y).powi(2) * 2.;
        let slope = width * (profile(y + 0.002) - profile(y - 0.002)) / (0.004 * height);
        let drift = -4. * lean * (0.7 - y) / height;
        let lo = ((center - radius) * n - 1.) as usize;
        let hi = (((center + radius) * n + 1.) as usize).min(stride);
        let tip = ((y - 0.13) * 7.5).clamp(0., 1.);
        for col in lo..hi {
            let x = (col as f32 + 0.5) / n - center;
            let z = (radius * radius - x * x).max(0.).sqrt();
            let normal_y = -(radius * slope + x * drift);
            let inv = (radius * radius + normal_y * normal_y).sqrt().recip();
            let (nx, ny, nz) = (x * inv, normal_y * inv, z * inv);
            let edge = (radius - x.abs()) * n * radius * inv;
            let alpha = (0.5 + edge).clamp(0., 1.);
            if alpha == 0. {
                continue;
            }
            let key = (-0.62 * nx - 0.55 * ny + 0.54 * nz).max(0.);
            let rim = (1. - nz).powi(3);
            let caustic = (0.27 * nx + 0.86 * ny + 0.43 * nz).max(0.).powi(6);
            let transmission = 1. / (1. + 41. * z * z);
            let glow = caustic * 0.72 + transmission * 0.40;
            // Two softboxes and a small catchlight reflected by the changing normal.
            let sx = (nx + 0.61 + ny * 0.17 - light) * 10.;
            let sy = (ny + 0.285) * 2.75;
            let d = sx * sx + sy * sy;
            let strip = (1. - d).clamp(0., 1.);
            let pinpoint =
                (1. - ((nx + 0.66 - light) * 19.).powi(2) - ((ny - 0.12) * 18.).powi(2)).max(0.);
            let flash = ((strip + pinpoint) * 1.35).min(1.) + 0.23 / (1. + d);
            let bounce = (nx * 0.89 + ny * 0.37 + nz * 0.26).max(0.).powi(24);
            let specular = (tip * flash + 0.23 * bounce + rim * 0.14).min(1.);
            let channel = |v: f32| (v + (255. - v) * specular) as u8;
            let c = [
                channel(102. + 132. * key + 170. * glow + 43. * rim),
                channel(1. + 11. * key + 28. * glow),
                channel(13. + 20. * key + 34. * glow),
                (255. * alpha) as u8,
            ];
            let i = (row * stride + col) * 4;
            data[i..i + 4].copy_from_slice(&c);
        }
    }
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
    fn movement_keeps_the_silhouette_inside_the_surface() {
        for (stretch, lean) in [(0., 0.), (-0.135, 0.11), (0.09, -0.12)] {
            let frame = render(SIDE, stretch, lean, 0.01);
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
