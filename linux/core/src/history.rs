//! Back/forward through followed links, each entry remembering its scroll position.
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub path: PathBuf,
    pub scroll_y: f64,
}

#[derive(Debug, Clone)]
pub struct History {
    entries: Vec<Entry>,
    index: usize,
}

impl History {
    pub fn new(path: PathBuf) -> History {
        History { entries: vec![Entry { path, scroll_y: 0.0 }], index: 0 }
    }

    /// Goes to `path`, dropping anything ahead of the current entry. The current file again is a no-op.
    pub fn visit(&mut self, path: PathBuf) {
        if self.current().path == path {
            return;
        }
        self.entries.truncate(self.index + 1);
        self.entries.push(Entry { path, scroll_y: 0.0 });
        self.index += 1;
    }

    pub fn back(&mut self) -> Option<&Entry> {
        if !self.can_back() {
            return None;
        }
        self.index -= 1;
        Some(&self.entries[self.index])
    }

    pub fn forward(&mut self) -> Option<&Entry> {
        if !self.can_forward() {
            return None;
        }
        self.index += 1;
        Some(&self.entries[self.index])
    }

    pub fn current(&self) -> &Entry {
        &self.entries[self.index]
    }

    pub fn set_scroll(&mut self, y: f64) {
        self.entries[self.index].scroll_y = y;
    }

    pub fn can_back(&self) -> bool {
        self.index > 0
    }

    pub fn can_forward(&self) -> bool {
        self.index + 1 < self.entries.len()
    }
}
