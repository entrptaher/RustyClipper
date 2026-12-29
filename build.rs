use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=macos/MediaWorker.swift");
    println!("cargo:rerun-if-changed=macos/Controls.swift");
    println!("cargo:rerun-if-env-changed=WEBP_PREFIX");
    println!("cargo:rerun-if-changed=macos/compile-worker.sh");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // Link just the in-window AppKit views into the app. MediaWorker has no UI.
    let object = out.join("Controls.o");
    let arch = if env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("aarch64") {
        "arm64"
    } else {
        "x86_64"
    };
    let status = Command::new("xcrun")
        .args(["swiftc", "-target", &format!("{arch}-apple-macosx15.0")])
        .args(["-parse-as-library", "-Osize", "-module-cache-path"])
        .arg(out.join("SwiftCache"))
        .args(["-emit-object", "macos/Controls.swift", "-o"])
        .arg(&object)
        .status()
        .expect("compiling AppKit views");
    assert!(status.success(), "could not compile AppKit views");
    let sdk = Command::new("xcrun")
        .arg("--show-sdk-path")
        .output()
        .unwrap();
    let sdk = String::from_utf8(sdk.stdout).unwrap();
    println!(
        "cargo:rustc-link-search=native={}/usr/lib/swift",
        sdk.trim()
    );
    println!(
        "cargo:rustc-link-arg-bin=bloodyclipper={}",
        object.display()
    );
    // Rust links with -nodefaultlibs. Swift's availability checks still need
    // the platform routines from the selected Xcode toolchain.
    let clang = Command::new("xcrun")
        .args(["clang", "--print-resource-dir"])
        .output()
        .expect("locating the Apple compiler runtime");
    let clang = String::from_utf8(clang.stdout).unwrap();
    println!(
        "cargo:rustc-link-arg-bin=bloodyclipper={}/lib/darwin/libclang_rt.osx.a",
        clang.trim()
    );
    println!("cargo:rustc-link-arg-bin=bloodyclipper=-mmacosx-version-min=15.0");
    println!("cargo:rustc-link-arg-bin=bloodyclipper=-Wl,-rpath,/usr/lib/swift");
    let webp = PathBuf::from(
        env::var_os("WEBP_PREFIX").unwrap_or_else(|| "/opt/homebrew/opt/webp".into()),
    );
    println!("cargo:rustc-check-cfg=cfg(has_webp)");
    if ["libwebp.a", "libwebpmux.a", "libsharpyuv.a"]
        .iter()
        .all(|file| webp.join("lib").join(file).is_file())
    {
        println!("cargo:rustc-cfg=has_webp");
    }
    let status = Command::new("sh")
        .arg("macos/compile-worker.sh")
        .arg(out.join("MediaWorker"))
        .arg(out.join("SwiftCache"))
        .status()
        .expect("building the macOS media worker");
    assert!(status.success(), "could not compile MediaWorker");
}
