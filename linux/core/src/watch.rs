//! Watches one file for changes. The parent folder is watched and events are filtered to the file's
//! name, so editors that save by writing a temporary file and renaming it over the original, or
//! that delete and recreate it, are followed. Bursts are merged: `on_change` runs once, 100 ms
//! after the last event. Dropping the `Watcher` stops it.
use notify::{RecursiveMode, Watcher as _};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

const DEBOUNCE: Duration = Duration::from_millis(100);

pub struct Watcher {
    // Dropping it closes the event channel, which ends the debounce thread.
    _inner: notify::RecommendedWatcher,
}

impl Watcher {
    /// `on_change` runs on a background thread.
    pub fn new(path: &Path, on_change: impl Fn() + Send + 'static) -> notify::Result<Watcher> {
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("/"));
        let name = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
        let (tx, rx) = mpsc::channel::<()>();
        let mut inner = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            let Ok(event) = res else { return };
            if event.kind.is_access() {
                return;
            }
            if event.paths.iter().any(|p| p.file_name() == Some(name.as_os_str())) {
                let _ = tx.send(());
            }
        })?;
        inner.watch(&dir, RecursiveMode::NonRecursive)?;
        std::thread::spawn(move || {
            while rx.recv().is_ok() {
                // Wait for the burst to end.
                loop {
                    match rx.recv_timeout(DEBOUNCE) {
                        Ok(()) => continue,
                        Err(mpsc::RecvTimeoutError::Timeout) => break,
                        Err(mpsc::RecvTimeoutError::Disconnected) => return,
                    }
                }
                on_change();
            }
        });
        Ok(Watcher { _inner: inner })
    }
}
