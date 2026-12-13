use marky_core::integration::{install_nautilus, nautilus_installed_for, ACCEL, SCRIPT_NAME};
use std::fs;
use std::os::unix::fs::PermissionsExt;

fn home(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("marky-home-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn install_nautilus_idempotent() {
    let h = home("idem");
    let accels = h.join(".config/nautilus/scripts-accels");
    fs::create_dir_all(accels.parent().unwrap()).unwrap();
    fs::write(&accels, "; my own shortcuts\n<Control>F12 Other script\n").unwrap();

    assert!(!nautilus_installed_for(&h));
    let bin = std::path::Path::new("/home/u/.local/bin/marky");
    install_nautilus(&h, bin).unwrap();
    install_nautilus(&h, bin).unwrap();
    assert!(nautilus_installed_for(&h));

    let script = h.join(".local/share/nautilus/scripts").join(SCRIPT_NAME);
    let body = fs::read_to_string(&script).unwrap();
    assert!(body.starts_with("#!/bin/sh\n"));
    // The absolute path: ~/.local/bin isn't always on the desktop session's PATH.
    assert!(body.contains("exec '/home/u/.local/bin/marky' --quick \"$1\""), "{body}");
    assert_eq!(fs::metadata(&script).unwrap().permissions().mode() & 0o777, 0o755);

    let a = fs::read_to_string(&accels).unwrap();
    assert!(a.contains("<Control>F12 Other script"), "keeps the user's lines: {a}");
    assert_eq!(a.matches(SCRIPT_NAME).count(), 1, "one line for ours: {a}");
    assert!(a.contains(&format!("{ACCEL} {SCRIPT_NAME}")), "{a}");
}

#[test]
fn install_nautilus_creates_missing_folders() {
    let h = home("fresh");
    install_nautilus(&h, std::path::Path::new("/usr/bin/marky")).unwrap();
    assert!(nautilus_installed_for(&h));
    assert!(h.join(".config/nautilus/scripts-accels").exists());
}
