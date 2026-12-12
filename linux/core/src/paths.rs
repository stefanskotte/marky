//! GitHub reads an image or link path that starts with "/" from the repository root, not the disk
//! root. Such paths are rewritten to the project's folder when that is where the file is; a path
//! that exists as written is left alone. Port of `Shared/RootRelativePaths.swift`.
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

fn attribute() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"(?i)(\b(?:src|href)=")(/[^/"][^"]*)(")"#).unwrap())
}

pub fn resolve_root_relative(html: &str, document: &Path) -> String {
    if !html.contains("=\"/") {
        return html.to_string();
    }
    let candidates = roots(document);
    attribute()
        .replace_all(html, |caps: &regex::Captures| {
            let value = &caps[2];
            let path = value.split(['?', '#']).next().unwrap_or(value).replace("&amp;", "&");
            let decoded = percent_decode(&path);
            let replacement = if Path::new(&decoded).exists() {
                None
            } else {
                candidates
                    .iter()
                    .find(|root| Path::new(&format!("{}{}", root.display(), decoded)).exists())
                    .map(|root| format!("{}{}", percent_encode_path(&root.to_string_lossy()), value))
            };
            format!("{}{}{}", &caps[1], replacement.as_deref().unwrap_or(value), &caps[3])
        })
        .into_owned()
}

/// The git repository root when there is one (GitHub's meaning of "/"); otherwise, for a copy
/// without .git, the document's folder and its parents up to the home folder (at most 20).
pub fn roots(document: &Path) -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut dir = document.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("/"));
    let mut chain = Vec::new();
    for _ in 0..20 {
        if dir.join(".git").exists() {
            return vec![dir];
        }
        chain.push(dir.clone());
        if home.as_deref() == Some(dir.as_path()) {
            break;
        }
        match dir.parent() {
            Some(parent) if parent != dir => dir = parent.to_path_buf(),
            _ => break,
        }
    }
    chain
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Some(b) = std::str::from_utf8(&bytes[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn percent_encode_path(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}
