use marky_core::history::History;
use std::path::PathBuf;

#[test]
fn history_back_forward_keeps_scroll() {
    let (a, b, c) = (PathBuf::from("/a.md"), PathBuf::from("/b.md"), PathBuf::from("/c.md"));
    let mut h = History::new(a.clone());
    assert!(!h.can_back() && !h.can_forward());
    h.set_scroll(120.0);
    h.visit(b.clone());
    assert_eq!(h.current().path, b);
    assert_eq!(h.current().scroll_y, 0.0);
    assert!(h.can_back());

    let back = h.back().unwrap().clone();
    assert_eq!((back.path, back.scroll_y), (a.clone(), 120.0));
    assert!(h.can_forward());
    assert_eq!(h.forward().unwrap().path, b);
    assert!(h.forward().is_none());

    h.back();
    h.visit(c.clone());
    assert!(!h.can_forward(), "visiting clears forward");
    assert_eq!(h.back().unwrap().path, a);
}

#[test]
fn visiting_the_current_file_does_not_duplicate() {
    let mut h = History::new(PathBuf::from("/a.md"));
    h.visit(PathBuf::from("/a.md"));
    assert!(!h.can_back());
}
