//! Single-frame, lossless PNG work. No window, clipboard or filesystem access.
use png::{BitDepth, ColorType, Decoder, Info, OutputInfo, Transformations};
use std::io::Cursor;

pub const MAX_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_PIXELS: u64 = 16_777_216;
pub const SIDE: usize = 80;
pub const PREVIEW_BYTES: usize = SIDE * SIDE * 4;
pub const TOO_LARGE: &str = "Try a PNG under 64 MiB and 16.7 megapixels.";
const INVALID: &str = "Can't read this PNG. Try another image.";
const MISMATCH: &str = "The image changed during compression. Original kept.";

struct Decoded {
    info: Info<'static>,
    frame: OutputInfo,
    pixels: Vec<u8>,
}

fn decode(bytes: &[u8]) -> Result<Decoded, &'static str> {
    let mut decoder = Decoder::new(Cursor::new(bytes));
    // Normalize palettes, transparency chunks and low bit depths, keeping
    // 16-bit channels intact so a change to a low byte fails verification.
    decoder.set_transformations(Transformations::EXPAND | Transformations::ALPHA);
    decoder.set_ignore_text_chunk(true);
    let mut reader = decoder.read_info().map_err(|_| INVALID)?;
    let info = reader.info();
    if info.animation_control.is_some() {
        return Err("Animated PNGs aren't supported yet.");
    }
    if u64::from(info.width) * u64::from(info.height) > MAX_PIXELS {
        return Err(TOO_LARGE);
    }
    let len = reader.output_buffer_size().ok_or(TOO_LARGE)?;
    let mut pixels = vec![0; len];
    let frame = reader.next_frame(&mut pixels).map_err(|_| INVALID)?;
    reader.finish().map_err(|_| INVALID)?;
    Ok(Decoded {
        info: reader.info().clone(),
        frame,
        pixels,
    })
}

impl Decoded {
    fn rgba(&self, index: usize) -> [u16; 4] {
        let wide = self.frame.bit_depth == BitDepth::Sixteen;
        let stride = self.frame.color_type.samples() * if wide { 2 } else { 1 };
        let pixel = &self.pixels[index * stride..][..stride];
        let channel = |i: usize| {
            if wide {
                u16::from_be_bytes([pixel[2 * i], pixel[2 * i + 1]])
            } else {
                u16::from(pixel[i]) * 257
            }
        };
        match self.frame.color_type {
            ColorType::GrayscaleAlpha => [channel(0), channel(0), channel(0), channel(1)],
            ColorType::Rgba => [channel(0), channel(1), channel(2), channel(3)],
            _ => unreachable!("png::Transformations::ALPHA adds an alpha channel"),
        }
    }

    // Downsample the pixels already decoded inside the isolated worker.
    // Preserve the whole image and letterbox non-square captures.
    fn thumbnail(&self) -> Vec<u8> {
        let (width, height) = (self.info.width as usize, self.info.height as usize);
        let edge = width.max(height);
        let w = (width * SIDE / edge).max(1);
        let h = (height * SIDE / edge).max(1);
        let mut result = vec![0; PREVIEW_BYTES];
        for y in 0..h {
            for x in 0..w {
                let i = ((y + (SIDE - h) / 2) * SIDE + x + (SIDE - w) / 2) * 4;
                let source =
                    ((2 * y + 1) * height / (2 * h)) * width + (2 * x + 1) * width / (2 * w);
                let rgba = self.rgba(source);
                result[i..i + 4].copy_from_slice(&rgba.map(|v| (v >> 8) as u8));
            }
        }
        result
    }

    fn matches(&self, other: &Self) -> bool {
        let (a, b) = (&self.info, &other.info);
        a.width == b.width
            && a.height == b.height
            && a.icc_profile == b.icc_profile
            && a.srgb == b.srgb
            && a.source_gamma == b.source_gamma
            && a.source_chromaticities == b.source_chromaticities
            && a.coding_independent_code_points == b.coding_independent_code_points
            && a.mastering_display_color_volume == b.mastering_display_color_volume
            && a.content_light_level == b.content_light_level
            && a.exif_metadata == b.exif_metadata
            && if self.frame.color_type == other.frame.color_type
                && self.frame.bit_depth == other.frame.bit_depth
            {
                self.pixels == other.pixels
            } else {
                (0..a.width as usize * a.height as usize).all(|i| self.rgba(i) == other.rgba(i))
            }
    }
}

pub fn optimize(
    input: &[u8],
    preview: Option<&mut Vec<u8>>,
    quality: crate::settings::Quality,
) -> Result<Option<Vec<u8>>, &'static str> {
    if input.len() > MAX_BYTES {
        return Err(TOO_LARGE);
    }
    let original = decode(input)?;
    if let Some(pixels) = preview {
        *pixels = original.thumbnail();
    }
    let options = oxipng::Options::from_preset(
        if matches!(
            quality,
            crate::settings::Quality::Small | crate::settings::Quality::Aggressive
        ) {
            3
        } else {
            1
        },
    );
    let candidate = oxipng::optimize_from_memory(input, &options)
        .map_err(|_| "Couldn't optimize this PNG. Original kept.")?;
    if candidate.len() >= input.len() {
        return Ok(None);
    }
    let checked = decode(&candidate).map_err(|_| MISMATCH)?;
    if !original.matches(&checked) {
        return Err(MISMATCH);
    }
    Ok(Some(candidate))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn optimize(input: &[u8]) -> Result<Option<Vec<u8>>, &'static str> {
        super::optimize(input, None, Default::default())
    }

    pub fn sample() -> Vec<u8> {
        let mut data = Vec::new();
        let mut encoder = png::Encoder::new(&mut data, 96, 64);
        encoder.set_color(ColorType::Rgba);
        encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
        encoder.set_compression(png::Compression::NoCompression);
        let mut pixels = vec![0u8; 96 * 64 * 4];
        for (i, px) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            px.copy_from_slice(&[5, 150, 105, (i % 96) as u8]);
        }
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&pixels)
            .unwrap();
        data
    }

    #[test]
    fn reduces_png_without_changing_transparency_or_colour() {
        let input = sample();
        let output = optimize(&input).unwrap().unwrap();
        assert!(output.len() * 100 <= input.len() * 97);
        let source = decode(&input).unwrap();
        let mut smaller = decode(&output).unwrap();
        assert!(source.matches(&smaller));
        smaller.info.srgb = None;
        assert!(!source.matches(&smaller));
        smaller.info.srgb = source.info.srgb;
        smaller.pixels[3] ^= 1;
        assert!(!source.matches(&smaller));
        assert_eq!(optimize(&output).unwrap(), None);
    }

    #[test]
    fn rejects_non_png_and_truncated_data() {
        assert_eq!(optimize(b"not png"), Err(INVALID));
        let png = sample();
        assert_eq!(optimize(&png[..png.len() - 12]), Err(INVALID));
    }

    #[test]
    fn compares_greyscale_and_rgb_without_rounding_16_bit_channels() {
        fn pixel(kind: ColorType, depth: BitDepth, pixel: &[u8]) -> Decoded {
            let mut bytes = Vec::new();
            let mut encoder = png::Encoder::new(&mut bytes, 1, 1);
            encoder.set_color(kind);
            encoder.set_depth(depth);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(pixel)
                .unwrap();
            decode(&bytes).unwrap()
        }
        let gray = pixel(ColorType::Grayscale, BitDepth::Eight, &[32]);
        let mut rgb = pixel(ColorType::Rgb, BitDepth::Sixteen, &[32; 6]);
        assert!(gray.matches(&rgb));
        rgb.pixels[1] ^= 1;
        assert!(!gray.matches(&rgb));
    }

    #[test]
    fn refuses_oversized_headers_before_allocating_pixels() {
        let mut data = Vec::new();
        let encoder = png::Encoder::new(&mut data, 4097, 4096);
        let mut writer = encoder.write_header().unwrap();
        writer.write_chunk(png::chunk::IDAT, &[]).unwrap();
        drop(writer);
        assert_eq!(optimize(&data), Err(TOO_LARGE));
    }

    #[test]
    fn rejects_animation() {
        let mut data = Vec::new();
        let mut encoder = png::Encoder::new(&mut data, 1, 1);
        encoder.set_animated(2, 0).unwrap();
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[0]).unwrap();
        writer.write_image_data(&[1]).unwrap();
        writer.finish().unwrap();
        assert!(optimize(&data).unwrap_err().contains("Animated"));
    }
}
