//! File-manager integration that lives in the user's home (packages can't write there):
//! a "Quick view (Marky)" script in Files (Nautilus) with a keyboard shortcut.
//! (The Dolphin service menu and the thumbnailer are installed system-wide by the package.)
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

pub const SCRIPT_NAME: &str = "Quick view (Marky)";

/// Nautilus keeps Space for its own previewer (Sushi), so the script gets Ctrl+Space.
pub const ACCEL: &str = "<Control>space";

/// The script runs `marky` by its absolute path: `~/.local/bin` (tarball installs) isn't always on
/// the desktop session's PATH.
fn script(marky: &Path) -> String {
    let quoted = marky.to_string_lossy().replace('\'', "'\\''");
    format!("#!/bin/sh\n# Added by Marky: quick view of the selected Markdown file.\nexec '{quoted}' --quick \"$1\"\n")
}

fn script_path(home: &Path) -> PathBuf {
    home.join(".local/share/nautilus/scripts").join(SCRIPT_NAME)
}

fn accels_path(home: &Path) -> PathBuf {
    home.join(".config/nautilus/scripts-accels")
}

pub fn nautilus_installed_for(home: &Path) -> bool {
    script_path(home).exists()
}

/// Writes the script and its shortcut; running it again changes nothing. Other lines in
/// `scripts-accels` are kept.
pub fn install_nautilus(home: &Path, marky: &Path) -> io::Result<()> {
    let script = script_path(home);
    std::fs::create_dir_all(script.parent().unwrap_or(home))?;
    std::fs::write(&script, self::script(marky))?;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))?;

    let accels = accels_path(home);
    std::fs::create_dir_all(accels.parent().unwrap_or(home))?;
    let existing = std::fs::read_to_string(&accels).unwrap_or_default();
    let mut lines: Vec<&str> = existing.lines().filter(|l| !l.trim_end().ends_with(SCRIPT_NAME)).collect();
    let ours = format!("{ACCEL} {SCRIPT_NAME}");
    lines.push(&ours);
    std::fs::write(&accels, lines.join("\n") + "\n")
}
