//! The HTML page around rendered Markdown (mirrors `MarkdownRenderer.page` on Mac).
use crate::resources::{GITHUB_CSS, MARKDOWN_CSS};
use crate::settings::{Settings, Style};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

impl Theme {
    fn name(self) -> &'static str {
        match self {
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }
}

/// Document JavaScript never runs: raw HTML in a Markdown file must not run scripts. Same as Mac,
/// with `file:` for local images (Mac uses its own `marky-doc:` scheme).
pub const CONTENT_SECURITY_POLICY: &str = "default-src 'none'; img-src * data: blob: file:; media-src * file:; \
style-src 'unsafe-inline'; font-src data: file:; script-src 'none'; base-uri 'none'; form-action 'none'";

/// The Mac app's default look (system font, 16 px, medium width) with a Linux font stack.
const STYLE_VARS: &str =
    ":root{--marky-font:system-ui, Cantarell, \"Noto Sans\", \"DejaVu Sans\", sans-serif;--marky-size:16px;--marky-width:860px;}";

pub fn page(body: &str, title: &str, settings: &Settings, theme: Theme) -> String {
    let github = settings.style == Style::Github;
    format!(
        "<!doctype html>\n<html data-theme=\"{theme}\"{gh}>\n<head>\n<meta charset=\"utf-8\">\n\
<meta http-equiv=\"Content-Security-Policy\" content=\"{csp}\">\n\
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{title}</title>\n\
<style>{MARKDOWN_CSS}</style>\n<style>{GITHUB_CSS}</style>\n<style id=\"marky-vars\">{STYLE_VARS}</style>\n</head>\n<body>\n\
<article id=\"content\"{body_class}>\n{body}\n</article>\n</body>\n</html>\n",
        theme = theme.name(),
        gh = if github { " class=\"gh\"" } else { "" },
        csp = CONTENT_SECURITY_POLICY,
        title = escape(title),
        body_class = if github { " class=\"markdown-body\"" } else { "" },
    )
}

/// A page saying why a document can't be shown.
pub fn error_page(message: &str, theme: Theme) -> String {
    page(&format!("<p class=\"marky-error\">{}</p>", escape(message)), "Marky", &Settings::default(), theme)
}

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
