//! What a click on a link in a document does. The page's base URI is the document's own
//! `file://` URL, so WebKit hands over absolute URIs (`#x` arrives as `file:///…/doc.md#x`).
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub enum LinkAction {
    /// An anchor in the current document.
    ScrollTo(String),
    /// Another Markdown file, shown in the same window, optionally at an anchor.
    OpenDocument(PathBuf, Option<String>),
    /// Opened with the desktop's default app (web, mail, other local files).
    External(String),
    /// Never followed (`javascript:`, `data:` and anything unknown).
    Ignore,
}

const MARKDOWN_EXTENSIONS: [&str; 5] = ["md", "markdown", "mdown", "mkd", "mkdn"];

pub fn is_markdown(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| MARKDOWN_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

pub fn classify(uri: &str, current: &Path) -> LinkAction {
    if let Some(fragment) = uri.strip_prefix('#') {
        return LinkAction::ScrollTo(percent_decode(fragment));
    }
    let lower = uri.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:") {
        return LinkAction::External(uri.to_string());
    }
    let (target, fragment) = match uri.split_once('#') {
        Some((t, f)) => (t, Some(percent_decode(f)).filter(|f| !f.is_empty())),
        None => (uri, None),
    };
    let path = if let Some(p) = target.strip_prefix("file://") {
        PathBuf::from(percent_decode(p.split('?').next().unwrap_or(p)))
    } else if lower.contains(':') {
        return LinkAction::Ignore;
    } else {
        let dir = current.parent().unwrap_or(Path::new("/"));
        normalize(&dir.join(percent_decode(target)))
    };
    if path == current {
        return fragment.map(LinkAction::ScrollTo).unwrap_or(LinkAction::Ignore);
    }
    if is_markdown(&path) {
        return LinkAction::OpenDocument(path, fragment);
    }
    LinkAction::External(uri.to_string())
}

/// Removes `.` and `..` without touching the disk.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            if let Some(v) = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
