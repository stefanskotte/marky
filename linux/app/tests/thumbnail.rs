use std::path::{Path, PathBuf};
use std::process::Command;

fn sample(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Samples").join(name)
}

fn out(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("marky-thumb-{name}-{}.png", std::process::id()));
    let _ = std::fs::remove_file(&p);
    p
}

/// Width and height from a PNG's IHDR chunk.
fn png_size(path: &Path) -> (u32, u32) {
    let b = std::fs::read(path).unwrap();
    assert_eq!(&b[1..4], b"PNG", "not a PNG");
    let be = |i: usize| u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    (be(16), be(20))
}

fn thumbnail(input: &Path, output: &Path, size: u32, display: bool) -> std::process::ExitStatus {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_marky"));
    cmd.arg("--thumbnail").arg(input).arg(output).arg(size.to_string());
    if !display {
        cmd.env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY");
    }
    let mut child = cmd.spawn().unwrap();
    for _ in 0..300 {
        if let Some(status) = child.try_wait().unwrap() {
            return status;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let _ = child.kill();
    panic!("thumbnailer still running after 30 s");
}

#[test]
fn thumbnail_writes_png() {
    let o = out("web");
    assert!(thumbnail(&sample("Welcome.md"), &o, 256, true).success());
    let (w, h) = png_size(&o);
    assert!(w <= 256 && h <= 256 && w.max(h) == 256, "{w}x{h}");
    // Copy for the screenshot set when it exists.
    let _ = std::fs::copy(&o, Path::new(env!("CARGO_MANIFEST_DIR")).join("../shots/thumb-welcome.png"));
}

#[test]
fn thumbnail_text_fallback_without_display() {
    let o = out("text");
    assert!(thumbnail(&sample("Welcome.md"), &o, 128, false).success());
    let (w, h) = png_size(&o);
    assert!(w.max(h) == 128, "{w}x{h}");
    let _ = std::fs::copy(&o, Path::new(env!("CARGO_MANIFEST_DIR")).join("../shots/thumb-welcome-text.png"));
}

#[test]
fn thumbnail_is_fast() {
    let o = out("fast");
    let t = std::time::Instant::now();
    assert!(thumbnail(&sample("Welcome.md"), &o, 256, true).success());
    assert!(t.elapsed() < std::time::Duration::from_secs(1), "took {:?}", t.elapsed());
}

#[test]
fn thumbnail_binary_file_fails() {
    let input = std::env::temp_dir().join(format!("marky-binary-{}.md", std::process::id()));
    std::fs::write(&input, [0x7f, b'E', b'L', b'F', 0, 0, 0, 1, 2, 3]).unwrap();
    let o = out("binary");
    assert!(!thumbnail(&input, &o, 128, true).success());
    assert!(!o.exists());
}

#[test]
fn thumbnail_missing_file_fails() {
    let o = out("missing");
    assert!(!thumbnail(Path::new("/nonexistent/x.md"), &o, 128, true).success());
    assert!(!o.exists());
}
