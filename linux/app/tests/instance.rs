//! Runs under the dev harness's virtual display and session bus (`linux/dev.sh test`).
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn sample(name: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Samples").join(name).to_string_lossy().into_owned()
}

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

#[test]
fn second_launch_uses_running_instance() {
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
