use marky_core::watch::Watcher;
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("marky-watch-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// A watcher on `file` that sends () on each change.
fn watch(file: &PathBuf) -> (Watcher, mpsc::Receiver<()>) {
    let (tx, rx) = mpsc::channel();
    let w = Watcher::new(file, move || {
        let _ = tx.send(());
    })
    .unwrap();
    std::thread::sleep(Duration::from_millis(100));
    (w, rx)
}

fn fired(rx: &mpsc::Receiver<()>) -> bool {
    let got = rx.recv_timeout(Duration::from_secs(2)).is_ok();
    // Drain anything else from the same burst.
    while rx.recv_timeout(Duration::from_millis(300)).is_ok() {}
    got
}

#[test]
fn change_in_place_fires() {
    let d = dir("inplace");
    let f = d.join("a.md");
    fs::write(&f, "one").unwrap();
    let (_w, rx) = watch(&f);
    fs::write(&f, "two").unwrap();
    assert!(fired(&rx));
}

#[test]
fn replace_by_rename_fires_and_keeps_watching() {
    let d = dir("rename");
    let f = d.join("a.md");
    fs::write(&f, "one").unwrap();
    let (_w, rx) = watch(&f);
    let tmp = d.join(".a.md.swp");
    fs::write(&tmp, "two").unwrap();
    fs::rename(&tmp, &f).unwrap();
    assert!(fired(&rx), "first replace");
    fs::write(&tmp, "three").unwrap();
    fs::rename(&tmp, &f).unwrap();
    assert!(fired(&rx), "second replace");
}

#[test]
fn delete_then_create_fires() {
    let d = dir("recreate");
    let f = d.join("a.md");
    fs::write(&f, "one").unwrap();
    let (_w, rx) = watch(&f);
    fs::remove_file(&f).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    while rx.recv_timeout(Duration::from_millis(200)).is_ok() {}
    fs::write(&f, "back").unwrap();
    assert!(fired(&rx));
}

#[test]
fn other_files_ignored() {
    let d = dir("other");
    let f = d.join("a.md");
    fs::write(&f, "one").unwrap();
    let (_w, rx) = watch(&f);
    fs::write(d.join("b.md"), "x").unwrap();
    assert!(rx.recv_timeout(Duration::from_millis(800)).is_err());
}

#[test]
fn dropping_stops_watching() {
    let d = dir("drop");
    let f = d.join("a.md");
    fs::write(&f, "one").unwrap();
    let (w, rx) = watch(&f);
    drop(w);
    fs::write(&f, "two").unwrap();
    assert!(rx.recv_timeout(Duration::from_millis(800)).is_err());
}
