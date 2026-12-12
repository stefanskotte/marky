//! The shared renderer files (the same ones the Mac app uses), embedded in the binary.

macro_rules! shared {
    ($name:literal) => {
        include_str!(concat!("../../../Shared/Resources/", $name))
    };
}

/// A script by its base name (as the Mac app names them), or `None`.
pub fn script(name: &str) -> Option<&'static str> {
    Some(match name {
        "markdown-it.min" => shared!("markdown-it.min.js"),
        "markdown-it-footnote.min" => shared!("markdown-it-footnote.min.js"),
        "markdown-it-emoji.min" => shared!("markdown-it-emoji.min.js"),
        "highlight.min" => shared!("highlight.min.js"),
        "render" => shared!("render.js"),
        "wavedrom.min" => shared!("wavedrom.min.js"),
        "mermaid.min" => include_str!("../../../Marky/Resources/mermaid.min.js"),
        _ => return None,
    })
}

pub const MARKDOWN_CSS: &str = shared!("markdown.css");
pub const GITHUB_CSS: &str = shared!("github.css");
