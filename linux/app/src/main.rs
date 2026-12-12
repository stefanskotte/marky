mod mermaid;
mod shared;
mod thumbnail;
mod window;

use adw::prelude::*;
use gtk::{gio, glib};
use window::ViewerWindow;

/// Called after every page load (Mermaid hooks in here).
pub fn after_load(window: &ViewerWindow) {
    window.draw_pending_mermaid();
    debug_eval(window);
}

/// Test hook: `MARKY_DEBUG_EVAL=<script>` runs once in the app's script world after the first page
/// load (the Docker screenshot harness uses it to click links without synthetic input).
fn debug_eval(window: &ViewerWindow) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static DONE: AtomicBool = AtomicBool::new(false);
    if std::env::var_os("MARKY_DEBUG_EVAL").is_none() && std::env::var_os("MARKY_DEBUG_FIND").is_none() {
        return;
    }
    if DONE.swap(true, Ordering::SeqCst) {
        return;
    }
    // `MARKY_DEBUG_FIND=<text>` opens the find bar with <text>; `MARKY_DEBUG_ZOOM=<level>` zooms.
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

fn main() -> glib::ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--thumbnail") {
        return match (args.get(2), args.get(3), args.get(4).and_then(|s| s.parse().ok())) {
            (Some(i), Some(o), Some(size)) => thumbnail::run(i.as_ref(), o.as_ref(), size),
            _ => glib::ExitCode::FAILURE,
        };
    }
    let app = adw::Application::builder().application_id("dk.enhance_it.Marky").flags(gio::ApplicationFlags::HANDLES_OPEN).build();
    app.connect_open(|app, files, _| {
        for file in files {
            if let Some(path) = file.path() {
                ViewerWindow::open(app, &path);
            }
        }
    });
    app.connect_activate(|app| choose_file(app));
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
            ViewerWindow::open(&app, &path);
        }
        drop(hold);
    });
}
