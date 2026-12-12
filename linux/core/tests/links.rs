use marky_core::links::{classify, LinkAction};
use std::path::{Path, PathBuf};

const DOC: &str = "/home/u/proj/docs/readme.md";

#[test]
fn classify_links() {
    let doc = Path::new(DOC);
    assert_eq!(classify("#usage", doc), LinkAction::ScrollTo("usage".into()));
    assert_eq!(
        classify("file:///home/u/proj/docs/readme.md#usage", doc),
        LinkAction::ScrollTo("usage".into()),
        "a link to the same file with a fragment scrolls"
    );
    assert_eq!(
        classify("../x.md#part", doc),
        LinkAction::OpenDocument(PathBuf::from("/home/u/proj/x.md"), Some("part".into()))
    );
    assert_eq!(
        classify("file:///home/u/proj/docs/Other%20File.markdown", doc),
        LinkAction::OpenDocument(PathBuf::from("/home/u/proj/docs/Other File.markdown"), None)
    );
    assert_eq!(classify("https://example.com/a", doc), LinkAction::External("https://example.com/a".into()));
    assert_eq!(classify("mailto:a@b.c", doc), LinkAction::External("mailto:a@b.c".into()));
    assert_eq!(classify("javascript:alert(1)", doc), LinkAction::Ignore);
    assert_eq!(classify("JavaScript:alert(1)", doc), LinkAction::Ignore);
    assert_eq!(classify("data:text/html,x", doc), LinkAction::Ignore);
}

#[test]
fn other_local_files_open_with_the_default_app() {
    let doc = Path::new(DOC);
    assert_eq!(
        classify("file:///home/u/proj/docs/image.png", doc),
        LinkAction::External("file:///home/u/proj/docs/image.png".into())
    );
}
