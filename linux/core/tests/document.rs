use marky_core::document::read_document;
use std::fs;

fn file(name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("marky-doc-{name}-{}", std::process::id()));
    fs::write(&p, bytes).unwrap();
    p
}

#[test]
fn reads_text_and_utf16() {
    assert_eq!(read_document(&file("a.md", b"# hi")).unwrap(), "# hi");
    let mut utf16 = vec![0xFF, 0xFE];
    for u in "# Å".encode_utf16() {
        utf16.extend_from_slice(&u.to_le_bytes());
    }
    assert_eq!(read_document(&file("u.md", &utf16)).unwrap(), "# Å");
}

#[test]
fn refuses_binary_folders_and_missing_files() {
    let e = read_document(&file("bin.md", &[0x7f, b'E', b'L', b'F', 0, 1])).unwrap_err();
    assert!(e.contains("isn't a text file"), "{e}");
    let e = read_document(&std::env::temp_dir()).unwrap_err();
    assert!(e.contains("is a folder"), "{e}");
    let e = read_document(std::path::Path::new("/nonexistent/x.md")).unwrap_err();
    assert!(e.contains("doesn't exist"), "{e}");
}
