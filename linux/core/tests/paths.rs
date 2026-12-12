use marky_core::paths::{resolve_root_relative, roots};
use std::fs;

fn tempdir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("marky-paths-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn root_relative_rewritten_to_git_root() {
    let root = tempdir("git");
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::create_dir_all(root.join("img")).unwrap();
    fs::create_dir_all(root.join("docs")).unwrap();
    fs::write(root.join("img/a.png"), b"png").unwrap();
    let doc = root.join("docs/x.md");
    let html = r#"<img src="/img/a.png"> <a href="/etc/hostname">h</a> <a href="/missing.md">m</a>"#;
    let out = resolve_root_relative(html, &doc);
    assert!(out.contains(&format!("src=\"{}/img/a.png\"", root.display())), "{out}");
    // A path that exists as written, or nowhere, is left alone.
    if std::path::Path::new("/etc/hostname").exists() {
        assert!(out.contains("href=\"/etc/hostname\""), "{out}");
    }
    assert!(out.contains("href=\"/missing.md\""), "{out}");
}

#[test]
fn roots_without_git_are_folder_and_parents() {
    let root = tempdir("nogit");
    fs::create_dir_all(root.join("a/b")).unwrap();
    let r = roots(&root.join("a/b/x.md"));
    assert_eq!(r[0], root.join("a/b"));
    assert_eq!(r[1], root.join("a"));
    assert!(r.len() <= 20);
}
