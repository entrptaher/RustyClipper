//! Drive Rune's actual press, drop, scrolling and window-resize handlers.
//! No system clipboard reads or writes are needed for these gestures.
#![cfg(feature = "tooling")]

use std::process::Command;

fn render(events: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("actions.json");
    let tree = dir.path().join("tray.json");
    std::fs::write(&script, events).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_rustyclipper"))
        .arg("--script")
        .arg(script)
        .args(["--frames", "240", "--tree"])
        .arg(&tree)
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    std::fs::read_to_string(tree).unwrap()
}

#[test]
fn expand_pause_append_cancel_one_and_collapse() {
    let tree = render(
        r#"[
        {"t":0.02,"type":"tap","key":"drop"},
        {"t":0.8,"type":"tap","key":"pause"},
        {"t":1.1,"drop_files":{"paths":["one.png","two.png"],"key":"tray"}},
        {"t":1.8,"drop_files":{"paths":["three.png"],"key":"tray"}},
        {"t":2.2,"type":"tap","key":"cancel-2"},
        {"t":3.1,"type":"tap","key":"collapse"}
    ]"#,
    );
    assert!(tree.contains(r#""key": "drop""#));
    // Adding an explicit batch replaces the outgoing selection. The earlier item
    // stays in the tray without being silently attached to the next chat.
    assert!(tree.contains(r#""text": "1""#));
}

#[test]
fn cancel_all_empties_pending_rows_and_keeps_tray_open() {
    let tree = render(
        r#"[
        {"t":0.02,"type":"tap","key":"drop"},
        {"t":0.8,"type":"tap","key":"pause"},
        {"t":1.1,"drop_files":{"paths":["a.png","b.png","c.png","d.png","e.png","f.png"],"key":"tray"}},
        {"t":2.1,"type":"tap","key":"cancel-all"}
    ]"#,
    );
    assert!(tree.contains(r#""key": "choose-area""#));
    assert!(tree.contains("Queue paused"));
    assert!(!tree.contains("cancel-all"));
}

#[test]
fn settings_switch_to_manual_and_allow_a_mixed_batch() {
    let tree = render(
        r#"[
        {"t":0.02,"type":"tap","key":"drop"},
        {"t":0.8,"type":"tap","key":"settings"},
        {"t":1.05,"type":"tap","key":"automation"},
        {"t":1.30,"type":"tap","key":"auto"},
        {"t":1.55,"type":"tap","key":"export"},
        {"t":1.80,"type":"tap","key":"quality"},
        {"t":2.00,"type":"menu-pick","id":"aggressive"},
        {"t":2.22,"type":"tap","key":"done"},
        {"t":2.8,"drop_files":{"paths":["paper.pdf","movie.mov","photo.jpg"],"key":"tray"}}
    ]"#,
    );
    assert!(tree.contains("Compress 3"));
    assert_eq!(
        tree.matches(r#""text": "Queued  ·  Aggressive""#).count(),
        3
    );
    assert!(!tree.contains("Compressing…"));
}

#[test]
fn settings_changes_are_reflected_in_the_tray() {
    let tree = render(
        r#"[
        {"t":0.02,"type":"tap","key":"drop"},
        {"t":0.8,"type":"tap","key":"settings"},
        {"t":1.05,"type":"tap","key":"automation"},
        {"t":1.30,"type":"tap","key":"watch"},
        {"t":1.55,"type":"tap","key":"export"},
        {"t":1.80,"type":"tap","key":"quality"},
        {"t":2.00,"type":"menu-pick","id":"aggressive"},
        {"t":2.22,"type":"tap","key":"done"}
    ]"#,
    );
    assert!(tree.contains(r#""text": "Aggressive""#));
    assert!(tree.contains("Auto-compress"));
}

#[test]
fn choose_subset_without_discarding_other_rows() {
    let tree = render(
        r#"[
        {"t":0.01,"type":"tap","key":"drop"},
        {"t":0.66,"type":"tap","key":"pause"},
        {"t":1.13,"drop_files":{"paths":["a.jpg","b.pdf","c.mov"],"key":"tray"}},
        {"t":2.00,"type":"tap","key":"select-2"}
    ]"#,
    );
    assert!(tree.contains("2 selected"));
    assert!(tree.contains("Compress 2"));
    assert!(tree.contains("b.pdf"));
    assert_eq!(tree.matches(r#""text": "Queued"#).count(), 3);
}

#[test]
fn command_m_preserves_an_unfinished_settings_draft() {
    let tree = render(
        r#"[
        {"t":0.02,"type":"tap","key":"drop"},
        {"t":0.70,"type":"tap","key":"limits"},
        {"t":0.82,"type":"menu-pick","id":"custom"},
        {"t":0.96,"type":"tap","key":"total"},
        {"t":1.12,"type":"type","text":"2.5"},
        {"t":1.53,"type":"key","cmd":true,"name":"m"},
        {"t":2.22,"type":"tap","key":"drop"},
        {"t":2.95,"type":"tap","key":"done"}
    ]"#,
    );
    assert!(tree.contains("2.50 MB total"));
}

#[test]
fn hover_close_hides_without_opening_the_tray() {
    let tree = render(
        r#"[
        {"t":0.02,"type":"move","x":32,"y":39},
        {"t":0.16,"type":"tap","key":"hide-drop"}
    ]"#,
    );
    assert!(tree.contains(r#""key": "hidden""#));
    assert!(!tree.contains(r#""key": "tray""#));
}

#[test]
fn animated_hide_and_reopen_preserve_waiting_files_and_controls() {
    let tree = render(
        r#"[
        {"t":0.02,"type":"tap","key":"drop"},
        {"t":0.8,"type":"tap","key":"pause"},
        {"t":1.2,"drop_files":{"paths":["Book.pdf","Recording.mov"],"key":"tray"}},
        {"t":2.0,"close_request":true},
        {"t":2.8,"reopen":true}
    ]"#,
    );
    for key in ["tray", "window-controls", "collapse", "quality", "compress"] {
        assert!(
            tree.contains(&format!(r#""key": "{key}""#)),
            "missing {key}"
        );
    }
    assert!(tree.contains("Compress 2"));
    assert!(!tree.contains(r#""text": "Hide""#));
    assert!(!tree.contains(r#""text": "Mini""#));
}

#[test]
fn editing_limits_across_tabs_keeps_one_draft() {
    let tree = render(
        r#"[
        {"t":0.02,"type":"tap","key":"drop"},
        {"t":0.70,"type":"tap","key":"limits"},
        {"t":0.82,"type":"menu-pick","id":"custom"},
        {"t":1.02,"type":"tap","key":"total"},
        {"t":1.28,"type":"type","text":"2.5"},
        {"t":1.58,"type":"tap","key":"automation"},
        {"t":1.86,"type":"tap","key":"auto"},
        {"t":2.14,"type":"tap","key":"targets"},
        {"t":2.44,"type":"tap","key":"done"}
    ]"#,
    );
    assert!(tree.contains("2.50 MB total"));
    assert!(tree.contains("Queue paused"));
    assert!(!tree.contains("preferences"));
}

#[test]
fn cancel_discards_all_sections_and_never_registers_login() {
    let tree = render(
        r#"[
        {"t":0.02,"type":"tap","key":"drop"},
        {"t":0.7,"type":"tap","key":"settings"},
        {"t":0.95,"type":"tap","key":"login"},
        {"t":1.2,"type":"tap","key":"automation"},
        {"t":1.45,"type":"tap","key":"auto"},
        {"t":1.7,"type":"tap","key":"export"},
        {"t":2.0,"type":"tap","key":"quality"},
        {"t":2.2,"type":"menu-pick","id":"aggressive"},
        {"t":2.45,"type":"tap","key":"cancel-editor"}
    ]"#,
    );
    assert!(tree.contains(r#""text": "Smart""#));
    assert!(!tree.contains(r#""text": "Aggressive""#));
    assert!(!tree.contains("Queue paused"));
}

#[test]
fn a_new_tray_starts_smart_without_a_size_requirement() {
    let tree = render(r#"[{"t":0.02,"type":"tap","key":"drop"}]"#);
    assert!(tree.contains(r#""text": "Smart""#));
    assert!(tree.contains(r#""text": "No limit""#));
}
