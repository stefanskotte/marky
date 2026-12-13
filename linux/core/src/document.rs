//! Reading a document from disk, with readable reasons when it can't be shown.
use crate::render::decode_text;
use std::path::Path;

/// The document's text, or a message saying why it can't be shown (folder, missing, no
/// permission, or not a text file).
pub fn read_document(path: &Path) -> Result<String, String> {
    let shown = path.display();
    if path.is_dir() {
        return Err(format!("{shown} is a folder, not a Markdown file."));
    }
    let bytes = std::fs::read(path).map_err(|e| {
        let reason = match e.kind() {
            std::io::ErrorKind::NotFound => "the file doesn't exist".to_string(),
            std::io::ErrorKind::PermissionDenied => "you don't have permission to read it".to_string(),
            _ => e.to_string().split(" (os error").next().unwrap_or_default().to_lowercase(),
        };
        format!("Can't open {shown}: {reason}.")
    })?;
    let utf16 = bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]);
    if !utf16 && bytes.iter().take(8192).any(|&b| b == 0) {
        return Err(format!("{shown} isn't a text file."));
    }
    Ok(decode_text(&bytes))
}
