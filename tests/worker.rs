use std::io::{Cursor, Write};
use std::process::{Command, Output, Stdio};

fn run(bytes: &[u8]) -> Output {
    invoke("--png-worker", bytes)
}

fn invoke(mode: &str, bytes: &[u8]) -> Output {
    let mut process = Command::new(env!("CARGO_BIN_EXE_bloodyclipper"))
        .arg(mode)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    process.stdin.take().unwrap().write_all(bytes).unwrap();
    process.wait_with_output().unwrap()
}

#[test]
fn worker_round_trip_and_skip() {
    let mut source = Vec::new();
    let mut encoder = png::Encoder::new(&mut source, 512, 512);
    encoder.set_compression(png::Compression::NoCompression);
    let pixels: Vec<u8> = (0..512 * 512).map(|n| (n % 256) as u8).collect();
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&pixels)
        .unwrap();

    let result = run(&source);
    assert!(result.status.success());
    assert!(result.stdout.len() < source.len());
    let mut decoder = png::Decoder::new(Cursor::new(&result.stdout));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().unwrap();
    let mut decoded = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut decoded).unwrap();
    assert_eq!(decoded, pixels);
    let queued = invoke("--queue-worker", &source);
    assert!(queued.status.success());
    assert_eq!(&queued.stdout[80 * 80 * 4..], result.stdout);

    let again = run(&result.stdout);
    assert!(again.status.success());
    assert!(again.stdout.is_empty());
}

#[test]
fn clipboard_bitmap_worker_returns_thumbnail_and_valid_png() {
    // A 2x2 grayscale TIFF with a single uncompressed strip.
    let mut data = b"II*\0\x08\0\0\0\x09\0".to_vec();
    for (tag, kind, value) in [
        (256_u16, 4_u16, 2_u32),
        (257, 4, 2),
        (258, 3, 8),
        (259, 3, 1),
        (262, 3, 1),
        (273, 4, 122),
        (277, 3, 1),
        (278, 4, 2),
        (279, 4, 4),
    ] {
        data.extend_from_slice(&tag.to_le_bytes());
        data.extend_from_slice(&kind.to_le_bytes());
        data.extend_from_slice(&1_u32.to_le_bytes());
        data.extend_from_slice(&value.to_le_bytes());
    }
    data.extend_from_slice(&[0, 0, 0, 0, 0, 100, 150, 255]);
    let output = invoke("--tiff-worker", &data);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result = &output.stdout[80 * 80 * 4 + 4..];
    let reader = png::Decoder::new(Cursor::new(result)).read_info().unwrap();
    assert_eq!(reader.info().size(), (2, 2));
}

#[test]
fn damaged_input_fails_without_emitting_a_file() {
    let result = run(b"broken input");
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stdout.is_empty());
    assert!(!result.stderr.is_empty());
}
