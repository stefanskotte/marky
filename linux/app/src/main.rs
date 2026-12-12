mod mermaid;
mod shared;
mod thumbnail;
mod window;

use adw::prelude::*;
use gtk::{gio, glib};
use marky_core::cli::{self, Command};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;
use window::{Mode, ViewerWindow};

static STARTED: OnceLock<Instant> = OnceLock::new();

/// `MARKY_DEBUG=1`: prints how long after start `what` happened.
pub fn mark(what: &str) {
    if std::env::var_os("MARKY_DEBUG").is_some() {
        if let Some(t) = STARTED.get() {
            eprintln!("marky: {what} at {} ms", t.elapsed().as_millis());
        }
    }
}

/// Called after every page load.
pub fn after_load(window: &ViewerWindow) {
    if std::env::var_os("MARKY_DEBUG").is_some() {
        static FIRST: std::sync::Once = std::sync::Once::new();
        FIRST.call_once(|| {
            if let Some(t) = STARTED.get() {
                eprintln!("marky: first page loaded {} ms after start", t.elapsed().as_millis());
            }
        });
    }
    window.draw_pending_mermaid();
    debug_eval(window);
}

fn main() -> glib::ExitCode {
    STARTED.get_or_init(Instant::now);
    let args: Vec<String> = std::env::args().collect();
    // These run in this process only, without the single-instance machinery.
    match cli::parse(&args) {
        Err(e) => {
            eprintln!("marky: {e}\n\n{}", cli::USAGE);
            return glib::ExitCode::FAILURE;
        }
        Ok(Command::Help) => {
            println!("{}", cli::USAGE);
            return glib::ExitCode::SUCCESS;
        }
        Ok(Command::Version) => {
            println!("marky {}", env!("CARGO_PKG_VERSION"));
            return glib::ExitCode::SUCCESS;
        }
        Ok(Command::Thumbnail { input, output, size }) => return thumbnail::run(&input, &output, size),
        Ok(_) => {}
    }

    // One process per user: a second launch passes its command line to the running one and exits.
    let app = adw::Application::builder()
        .application_id("dk.enhance_it.Marky")
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    app.connect_command_line(|app, cmdline| {
        mark("command line");
        let args: Vec<String> = cmdline.arguments().iter().map(|a| a.to_string_lossy().into_owned()).collect();
        let cwd = cmdline.cwd().unwrap_or_else(|| PathBuf::from("/"));
        let resolve = |p: &Path| if p.is_absolute() { p.to_path_buf() } else { cwd.join(p) };
        match cli::parse(&args) {
            Ok(Command::Open(files)) if files.is_empty() => choose_file(app),
            Ok(Command::Open(files)) => {
                for f in files {
                    ViewerWindow::open(app, &resolve(&f), Mode::Full);
                }
            }
            Ok(Command::Quick(f)) => {
                ViewerWindow::open(app, &resolve(&f), Mode::Quick);
            }
            Ok(Command::InstallIntegration) => {}
            Ok(_) | Err(_) => {}
        }
        0
    });
    let open = gio::SimpleAction::new("open", None);
    let weak = app.downgrade();
    open.connect_activate(move |_, _| {
        if let Some(app) = weak.upgrade() {
            choose_file(&app);
        }
    });
    app.add_action(&open);
    app.set_accels_for_action("app.open", &["<Control>o"]);
    app.run()
}

/// Asks for a Markdown file and opens it.
fn choose_file(app: &adw::Application) {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("Markdown"));
    filter.add_mime_type("text/markdown");
    for ext in ["md", "markdown", "mdown", "mkd", "mkdn"] {
        filter.add_suffix(ext);
    }
    let filters = gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    let dialog = gtk::FileDialog::builder().title("Open Markdown File").filters(&filters).build();
    let hold = app.hold();
    let app = app.clone();
    dialog.open(app.active_window().as_ref(), gio::Cancellable::NONE, move |result| {
        if let Some(path) = result.ok().and_then(|f| f.path()) {
            ViewerWindow::open(&app, &path, Mode::Full);
        }
        drop(hold);
    });
}

/// Test hooks for the Docker screenshot harness (no synthetic input), run once after the first
/// page load: `MARKY_DEBUG_FIND=<text>` opens the find bar, `MARKY_DEBUG_ZOOM=<level>` zooms,
/// `MARKY_DEBUG_EVAL=<script>` runs a script in the app's script world.
fn debug_eval(window: &ViewerWindow) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static DONE: AtomicBool = AtomicBool::new(false);
    if ["MARKY_DEBUG_EVAL", "MARKY_DEBUG_FIND", "MARKY_DEBUG_ZOOM"].iter().all(|v| std::env::var_os(v).is_none()) {
        return;
    }
    if DONE.swap(true, Ordering::SeqCst) {
        return;
    }
    if let Ok(text) = std::env::var("MARKY_DEBUG_FIND") {
        window.find(Some(&text));
    }
    if let Some(level) = std::env::var("MARKY_DEBUG_ZOOM").ok().and_then(|z| z.parse::<f64>().ok()) {
        window.zoom(Some(level - 1.0));
    }
    let Ok(script) = std::env::var("MARKY_DEBUG_EVAL") else { return };
    use webkit::prelude::*;
    window.view.evaluate_javascript(&script, Some(window::WORLD), None, gio::Cancellable::NONE, |r| {
        if let Err(e) = r {
            eprintln!("MARKY_DEBUG_EVAL: {e}");
        }
    });
}
