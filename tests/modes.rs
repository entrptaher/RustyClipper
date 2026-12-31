// Exercise the tray engine as a subprocess. All inputs stay in a private directory.
use serde_json::Value;
use std::{fs, path::Path, process::Command};

fn compress(path: &Path, flags: &[&str], expected: bool) -> Value {
    let result = Command::new(env!("CARGO_BIN_EXE_rustyclipper"))
        .args(["compress", "--json"])
        .args(flags)
        .arg(path)
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(result.status.success(), expected, "{report}");
    assert_eq!(report["ok"], expected);
    report
}

#[test]
fn lossless_never_transcodes_or_ignores_a_cap() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("vector.svg");
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><circle cx="5" cy="5" r="4"/></svg>"#;
    fs::write(&path, svg).unwrap();
    let report = compress(&path, &["--quality", "lossless"], true);
    assert_eq!(report["written"], false);
    assert_eq!(report["files"][0]["info"], "Original kept");
    assert_eq!(report["before"], report["after"]);
    for flag in ["--max-size", "--total"] {
        let report = compress(&path, &["--quality", "lossless", flag, "4"], false);
        assert_eq!(report["written"], false);
    }
    compress(&path, &["--quality", "lossless", "--format", "jpg"], false);
    assert_eq!(fs::read_to_string(&path).unwrap(), svg);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn lossless_png_round_trip_never_resizes_even_under_pressure() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("capture.png");
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 256, 256);
    encoder.set_compression(png::Compression::NoCompression);
    let expected: Vec<u8> = (0..65536).map(|i| (i % 256) as u8).collect();
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&expected)
        .unwrap();
    fs::write(&path, &bytes).unwrap();
    let report = compress(&path, &["--quality", "lossless"], true);
    let png = fs::read(report["files"][0]["output"].as_str().unwrap()).unwrap();
    assert!(png.len() < bytes.len());
    let mut reader = png::Decoder::new(std::io::Cursor::new(png))
        .read_info()
        .unwrap();
    let mut decoded = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut decoded).unwrap();
    assert_eq!(decoded, expected);
    let failed = compress(&path, &["--quality", "lossless", "--total", "8"], false);
    assert!(!failed["written"].as_bool().unwrap());
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
}
