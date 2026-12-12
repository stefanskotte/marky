//! Settings in `$XDG_CONFIG_HOME/marky/settings.toml` (default `~/.config/marky/settings.toml`).
//! Stage 1 only reads them; the viewer, quick view and thumbnailer share this one file.
use crate::render::RenderOptions;
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    #[default]
    Github,
    Marky,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub style: Style,
    pub highlight: bool,
    pub typographer: bool,
    /// Whether the viewer already offered to add Quick view to Files (Nautilus).
    pub asked_integration: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { style: Style::Github, highlight: true, typographer: true, asked_integration: false }
    }
}

impl Settings {
    pub fn path() -> PathBuf {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
        base.join("marky/settings.toml")
    }

    pub fn load() -> Settings {
        Self::load_from(&Self::path())
    }

    /// Defaults when the file is missing or can't be read; never fails.
    pub fn load_from(path: &Path) -> Settings {
        std::fs::read_to_string(path).ok().and_then(|s| toml::from_str(&s).ok()).unwrap_or_default()
    }

    /// Records that the viewer asked about adding Quick view to Files, keeping the file's other
    /// lines (and comments) as they are.
    pub fn remember_asked_integration(path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let mut lines: Vec<String> =
            text.lines().filter(|l| !l.trim_start().starts_with("asked_integration")).map(String::from).collect();
        lines.push("asked_integration = true".into());
        std::fs::write(path, lines.join("\n") + "\n")
    }

    pub fn render_options(&self) -> RenderOptions {
        RenderOptions { highlight: self.highlight, typographer: self.typographer }
    }
}
