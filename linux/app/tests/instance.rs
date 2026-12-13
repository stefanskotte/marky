//! Runs under the dev harness's virtual display and session bus (`linux/dev.sh test`).
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn sample(name: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Samples").join(name).to_string_lossy().into_owned()
}

/// The tests share one display (and the app's D-Bus name), so they run one at a time.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn visible_windows() -> usize {
    let out = Command::new("xdotool").args(["search", "--onlyvisible", "--name", "."]).output().unwrap();
    String::from_utf8_lossy(&out.stdout).lines().count()
}

fn wait_for(mut f: impl FnMut() -> bool, secs: u64) -> bool {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

fn inotify_instances(pid: u32) -> usize {
    std::fs::read_dir(format!("/proc/{pid}/fd"))
        .map(|d| {
            d.filter_map(|e| e.ok())
                .filter(|e| std::fs::read_link(e.path()).map(|l| l.to_string_lossy().contains("inotify")).unwrap_or(false))
                .count()
        })
        .unwrap_or(0)
}

/// Closed quick views must give back their WebView and file watcher (each watcher holds an
/// inotify instance; a user has only 128).
#[test]
fn closed_quick_views_are_freed() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let bin = env!("CARGO_BIN_EXE_marky");
    // MARKY_DEBUG_AUTOCLOSE: quick views close themselves after loading (test hook, no input needed).
    let mut first = Command::new(bin)
        .arg(sample("Welcome.md"))
        .env("MARKY_DEBUG_AUTOCLOSE", "1")
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let pid = first.id();
    assert!(wait_for(|| visible_windows() == 1, 20), "first window");
    std::thread::sleep(Duration::from_secs(1));
    let before = inotify_instances(pid);
    for _ in 0..8 {
        let status = Command::new(bin).args(["--quick", &sample("Second.md")]).stderr(Stdio::null()).status().unwrap();
        assert!(status.success());
        assert!(wait_for(|| visible_windows() == 1, 10), "quick view closed itself");
    }
    std::thread::sleep(Duration::from_secs(1));
    let after = inotify_instances(pid);
    let _ = first.kill();
    let _ = first.wait();
    assert!(after <= before + 1, "inotify instances grew from {before} to {after}");
}

#[test]
fn second_launch_uses_running_instance() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let bin = env!("CARGO_BIN_EXE_marky");
    let mut first = Command::new(bin).arg(sample("Welcome.md")).stderr(Stdio::null()).spawn().unwrap();
    assert!(wait_for(|| visible_windows() == 1, 20), "first window");

    // The second launch hands its file to the first process and exits.
    let mut second = Command::new(bin).args(["--quick", &sample("Second.md")]).stderr(Stdio::null()).spawn().unwrap();
    let exited = wait_for(|| second.try_wait().unwrap().is_some(), 10);
    let windows = wait_for(|| visible_windows() == 2, 10);
    let first_running = first.try_wait().unwrap().is_none();

    let _ = second.kill();
    let _ = first.kill();
    let _ = first.wait();
    assert!(exited, "second launch should exit after handing over");
    assert!(windows, "the running instance should open the quick view");
    assert!(first_running, "the first process keeps running");
}
