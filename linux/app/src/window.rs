//! A viewer window: one document at a time, with back/forward through followed links, an outline
//! of the headings, light/dark following the desktop, and reload (`reload`, used on file changes).
//!
//! Ownership: `OPEN` holds every open window; signal handlers and callbacks hold only weak
//! references, so closing a window frees its WebView, web process and file watcher.
use crate::shared;
use adw::prelude::*;
use gtk::{gdk, gio, glib};
use marky_core::document::read_document;
use marky_core::history::History;
use marky_core::links::{classify, is_markdown, LinkAction};
use marky_core::page::{error_page, page, Theme};
use marky_core::paths::resolve_root_relative;
use marky_core::render::Heading;
use marky_core::settings::Settings;
use std::cell::RefCell;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use webkit::prelude::*;

/// Script world for the app's own JavaScript; document scripts never run (see `page`).
pub const WORLD: &str = "marky";

const ZOOM_MIN: f64 = 0.5;
const ZOOM_MAX: f64 = 3.0;
const ZOOM_STEP: f64 = 0.1;

thread_local! {
    static OPEN: RefCell<Vec<ViewerWindow>> = const { RefCell::new(Vec::new()) };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// A normal window with a header bar.
    Full,
    /// A borderless quick view: Esc or Space closes it, Enter opens the file in a full window.
    Quick,
}

/// What to do once a page has loaded.
#[derive(Debug, Clone)]
enum AfterLoad {
    ScrollY(f64),
    Anchor(String),
}

struct State {
    history: History,
    base_uri: String,
    headings: Vec<Heading>,
    after_load: Option<AfterLoad>,
    /// The last scroll position read from (or restored on) a document page. A reload that can't
    /// read a fresh one (a load is still running, or the error page shows) uses this.
    scroll_y: f64,
    showing_error: bool,
    /// Mermaid sources on the current page with no drawing yet.
    mermaid_pending: Vec<String>,
    /// Sources this window already asked to draw (failed ones are not asked again).
    mermaid_requested: std::collections::HashSet<String>,
    /// Watches the current document; replaced when the window shows another file.
    watcher: Option<(PathBuf, marky_core::watch::Watcher)>,
    dark_handler: Option<glib::SignalHandlerId>,
}

pub struct Inner {
    pub window: adw::ApplicationWindow,
    pub view: webkit::WebView,
    title: adw::WindowTitle,
    outline: gtk::ListBox,
    outline_button: gtk::MenuButton,
    search_bar: gtk::SearchBar,
    search_entry: gtk::SearchEntry,
    search_count: gtk::Label,
    mode: Mode,
    state: RefCell<State>,
}

#[derive(Clone)]
pub struct ViewerWindow(Rc<Inner>);

impl Deref for ViewerWindow {
    type Target = Inner;
    fn deref(&self) -> &Inner {
        &self.0
    }
}

type WeakViewer = Weak<Inner>;

/// Runs `f` with the window if it's still open.
fn with(weak: &WeakViewer, f: impl FnOnce(ViewerWindow)) {
    if let Some(inner) = weak.upgrade() {
        f(ViewerWindow(inner));
    }
}

impl ViewerWindow {
    pub fn open(app: &adw::Application, path: &Path, mode: Mode) -> ViewerWindow {
        let path = absolute(path);
        let view = new_web_view();
        let title = adw::WindowTitle::new("Marky", "");
        let header = adw::HeaderBar::new();
        header.set_title_widget(Some(&title));

        let back = gtk::Button::builder().icon_name("go-previous-symbolic").tooltip_text("Back (Alt+Left)").action_name("win.back").build();
        let forward =
            gtk::Button::builder().icon_name("go-next-symbolic").tooltip_text("Forward (Alt+Right)").action_name("win.forward").build();
        header.pack_start(&back);
        header.pack_start(&forward);

        let outline = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["navigation-sidebar"]).build();
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(600)
            .min_content_width(280)
            .child(&outline)
            .build();
        let popover = gtk::Popover::builder().child(&scroller).build();
        let outline_button =
            gtk::MenuButton::builder().icon_name("view-list-symbolic").tooltip_text("Outline (Ctrl+Shift+O)").popover(&popover).build();
        header.pack_end(&outline_button);

        let search_entry = gtk::SearchEntry::builder().placeholder_text("Find in page").width_chars(30).build();
        let search_count = gtk::Label::builder().css_classes(["dim-label"]).build();
        let search_box = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        search_box.append(&search_entry);
        search_box.append(&search_count);
        let search_bar = gtk::SearchBar::builder().child(&search_box).show_close_button(true).build();
        search_bar.connect_entry(&search_entry);

        let toolbar = adw::ToolbarView::new();
        if mode == Mode::Full {
            toolbar.add_top_bar(&header);
        }
        toolbar.add_top_bar(&search_bar);

        let window = adw::ApplicationWindow::builder().application(app).default_width(980).default_height(900).build();
        if mode == Mode::Quick {
            let overlay = gtk::Overlay::builder().child(&view).build();
            let open_full = gtk::Button::builder()
                .label("Open in Marky")
                .tooltip_text("Open in a full window (Enter)")
                .css_classes(["pill", "osd"])
                .halign(gtk::Align::End)
                .valign(gtk::Align::Start)
                .margin_top(12)
                .margin_end(16)
                .action_name("win.open-full")
                .build();
            overlay.add_overlay(&open_full);
            toolbar.set_content(Some(&overlay));
            window.set_decorated(false);
            window.set_title(Some("Marky Quick View"));
            let (w, h) = quick_size(&window);
            window.set_default_size(w, h);
        } else {
            toolbar.set_content(Some(&view));
        }
        window.set_content(Some(&toolbar));

        let state = RefCell::new(State {
            history: History::new(path),
            base_uri: String::new(),
            headings: Vec::new(),
            after_load: None,
            scroll_y: 0.0,
            showing_error: false,
            mermaid_pending: Vec::new(),
            mermaid_requested: Default::default(),
            watcher: None,
            dark_handler: None,
        });
        let this = ViewerWindow(Rc::new(Inner {
            window,
            view,
            title,
            outline,
            outline_button,
            search_bar,
            search_entry,
            search_count,
            mode,
            state,
        }));
        OPEN.with(|open| open.borrow_mut().push(this.clone()));
        this.connect_find();
        this.install_actions(app);
        if mode == Mode::Quick {
            this.install_quick_keys(app);
        }
        this.connect_signals();
        this.show_current();
        this.window.present();
        this
    }

    fn downgrade(&self) -> WeakViewer {
        Rc::downgrade(&self.0)
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn current_path(&self) -> PathBuf {
        self.state.borrow().history.current().path.clone()
    }

    /// Shows `path`, adding it to the history (a followed link or a dropped file).
    pub fn show_path(&self, path: &Path, anchor: Option<String>) {
        let path = absolute(path);
        let weak = self.downgrade();
        self.with_scroll(move |y| {
            with(&weak, |this| {
                {
                    let mut s = this.state.borrow_mut();
                    s.history.set_scroll(y);
                    s.history.visit(path);
                    s.scroll_y = 0.0;
                    s.after_load = anchor.map(AfterLoad::Anchor);
                }
                this.show_current();
            })
        });
    }

    /// Renders the current document again, keeping the scroll position.
    pub fn reload(&self) {
        if std::env::var_os("MARKY_DEBUG").is_some() {
            eprintln!("marky: reload {}", self.current_path().display());
        }
        let (pending, showing_error, kept) = {
            let s = self.state.borrow();
            (matches!(s.after_load, Some(AfterLoad::ScrollY(_))), s.showing_error, s.scroll_y)
        };
        // A reload is already on its way (its page would report 0), or the error page shows:
        // keep the position we have rather than reading one.
        if pending || showing_error {
            if !pending {
                self.state.borrow_mut().after_load = Some(AfterLoad::ScrollY(kept));
            }
            self.show_current();
            return;
        }
        let weak = self.downgrade();
        self.with_scroll(move |y| {
            with(&weak, |this| {
                {
                    let mut s = this.state.borrow_mut();
                    s.scroll_y = y;
                    s.after_load = Some(AfterLoad::ScrollY(y));
                }
                this.show_current();
            })
        });
    }

    fn show_current(&self) {
        let path = self.current_path();
        crate::mark("render start");
        let theme = if adw::StyleManager::default().is_dark() { Theme::Dark } else { Theme::Light };
        let settings = Settings::load();
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let (html, title, headings, pending, error) = match read_document(&path) {
            Ok(text) => {
                let out = shared::render(&text, &settings);
                let html = resolve_root_relative(&out.html, &path);
                let title = out.title.clone().unwrap_or_else(|| name.clone());
                (page(&html, &title, &settings, theme), title, out.headings, out.mermaid_pending, false)
            }
            Err(message) => (error_page(&message, theme), name.clone(), Vec::new(), Vec::new(), true),
        };
        self.title.set_title(&title);
        self.title.set_subtitle(if title == name { "" } else { &name });
        self.window.set_title(Some(&title));
        self.set_outline(&headings);
        let base_uri = glib::filename_to_uri(&path, None).map(|u| u.to_string()).unwrap_or_default();
        {
            let mut s = self.state.borrow_mut();
            s.base_uri = base_uri.clone();
            s.headings = headings;
            s.mermaid_pending = pending;
            s.showing_error = error;
        }
        self.update_actions();
        self.watch(&path);
        crate::mark("render done, loading page");
        self.view.load_html(&html, Some(&base_uri));
    }

    /// Reloads on changes to `path` (keeps the existing watcher when it's the same file). The loop
    /// ends when the watcher is dropped (another file, or the window closed).
    fn watch(&self, path: &Path) {
        if self.state.borrow().watcher.as_ref().map(|(p, _)| p == path).unwrap_or(false) {
            return;
        }
        let (tx, rx) = async_channel::unbounded::<()>();
        let watcher = marky_core::watch::Watcher::new(path, move || {
            let _ = tx.send_blocking(());
        })
        .map_err(|e| eprintln!("marky: can't watch {}: {e}", path.display()))
        .ok();
        self.state.borrow_mut().watcher = watcher.map(|w| (path.to_path_buf(), w));
        let weak = self.downgrade();
        glib::spawn_future_local(async move {
            while rx.recv().await.is_ok() {
                let Some(inner) = weak.upgrade() else { break };
                ViewerWindow(inner).reload();
            }
        });
    }

    fn set_outline(&self, headings: &[Heading]) {
        while let Some(row) = self.outline.first_child() {
            self.outline.remove(&row);
        }
        for h in headings {
            let label = gtk::Label::builder()
                .label(&h.text)
                .xalign(0.0)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .margin_start(6 + 14 * (h.level.saturating_sub(1) as i32))
                .build();
            if h.level == 1 {
                label.add_css_class("heading");
            }
            self.outline.append(&label);
        }
        self.outline_button.set_sensitive(!headings.is_empty());
    }

    /// Calls `f` with the page's current scroll position (0 when it can't be read).
    fn with_scroll(&self, f: impl FnOnce(f64) + 'static) {
        self.view.evaluate_javascript("window.scrollY", Some(WORLD), None, gio::Cancellable::NONE, move |r| {
            f(r.ok().map(|v| v.to_double()).unwrap_or(0.0))
        });
    }

    /// Draws the page's Mermaid diagrams that have no drawing yet, then shows them.
    pub fn draw_pending_mermaid(&self) {
        let sources: Vec<String> = {
            let mut s = self.state.borrow_mut();
            let new: Vec<String> = s.mermaid_pending.iter().filter(|src| !s.mermaid_requested.contains(*src)).cloned().collect();
            s.mermaid_requested.extend(new.iter().cloned());
            new
        };
        if sources.is_empty() {
            return;
        }
        let weak = self.downgrade();
        crate::mermaid::draw(&self.view, sources, move |results| {
            shared::with_renderer(|r| r.store_mermaid(&results));
            with(&weak, |this| this.reload());
        });
    }

    pub fn scroll_to_anchor(&self, id: &str) {
        let script = format!(
            "(function(){{var e=document.getElementById({});if(e)e.scrollIntoView();}})()",
            serde_json::to_string(id).unwrap_or_default()
        );
        self.view.evaluate_javascript(&script, Some(WORLD), None, gio::Cancellable::NONE, |_| {});
    }

    fn connect_signals(&self) {
        let weak = self.downgrade();
        self.view.connect_load_changed(move |view, event| {
            if event != webkit::LoadEvent::Finished {
                return;
            }
            with(&weak, |this| {
                let after = this.state.borrow_mut().after_load.take();
                match after {
                    Some(AfterLoad::ScrollY(y)) if y > 0.0 => {
                        view.evaluate_javascript(&format!("window.scrollTo(0,{y})"), Some(WORLD), None, gio::Cancellable::NONE, |_| {});
                    }
                    Some(AfterLoad::Anchor(id)) => this.scroll_to_anchor(&id),
                    _ => {}
                }
                crate::after_load(&this);
            });
        });

        let weak = self.downgrade();
        self.view.connect_decide_policy(move |_, decision, kind| match weak.upgrade() {
            Some(inner) => ViewerWindow(inner).decide_policy(decision, kind),
            None => {
                decision.ignore();
                true
            }
        });

        let weak = self.downgrade();
        self.outline.connect_row_activated(move |_, row| {
            with(&weak, |this| {
                let id = this.state.borrow().headings.get(row.index() as usize).map(|h| h.id.clone());
                if let Some(id) = id {
                    this.scroll_to_anchor(&id);
                }
                this.outline_button.popdown();
            })
        });

        let weak = self.downgrade();
        let handler = adw::StyleManager::default().connect_dark_notify(move |_| with(&weak, |this| this.reload()));
        self.state.borrow_mut().dark_handler = Some(handler);

        let drop = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
        let weak = self.downgrade();
        drop.connect_drop(move |_, value, _, _| {
            let Ok(list) = value.get::<gdk::FileList>() else { return false };
            let Some(path) = list.files().iter().filter_map(|f| f.path()).find(|p| is_markdown(p)) else { return false };
            with(&weak, |this| this.show_path(&path, None));
            true
        });
        self.view.add_controller(drop);

        // Closing: stop watching and following the theme, close the web process, and let go.
        // (On close-request: `destroy` only comes once nothing holds the window, and OPEN does.)
        let weak = self.downgrade();
        self.window.connect_close_request(move |_| {
            let Some(inner) = weak.upgrade() else { return glib::Propagation::Proceed };
            {
                let mut s = inner.state.borrow_mut();
                s.watcher = None;
                if let Some(h) = s.dark_handler.take() {
                    adw::StyleManager::default().disconnect(h);
                }
            }
            inner.view.try_close();
            OPEN.with(|open| open.borrow_mut().retain(|w| !Rc::ptr_eq(&w.0, &inner)));
            glib::Propagation::Proceed
        });
    }

    /// Only the app's own page loads are allowed; clicks are handled here (never by WebKit).
    fn decide_policy(&self, decision: &webkit::PolicyDecision, kind: webkit::PolicyDecisionType) -> bool {
        if kind == webkit::PolicyDecisionType::Response {
            return false;
        }
        let Some(nav) = decision.downcast_ref::<webkit::NavigationPolicyDecision>() else { return false };
        let Some(mut action) = nav.navigation_action() else {
            decision.ignore();
            return true;
        };
        let uri = action.request().and_then(|r| r.uri()).map(|u| u.to_string()).unwrap_or_default();
        let nav_type = action.navigation_type();
        let own_load = kind == webkit::PolicyDecisionType::NavigationAction
            && nav_type == webkit::NavigationType::Other
            && uri == self.state.borrow().base_uri;
        if own_load {
            decision.use_();
            return true;
        }
        decision.ignore();
        if nav_type == webkit::NavigationType::LinkClicked {
            self.follow(&uri);
        }
        true
    }

    fn follow(&self, uri: &str) {
        match classify(uri, &self.current_path()) {
            LinkAction::ScrollTo(id) => self.scroll_to_anchor(&id),
            LinkAction::OpenDocument(path, anchor) => self.show_path(&path, anchor),
            LinkAction::External(uri) => gtk::UriLauncher::new(&uri).launch(Some(&self.window), gio::Cancellable::NONE, |_| {}),
            LinkAction::Ignore => {}
        }
    }

    /// Esc or Space closes the quick view (unless typing in the find bar); Enter opens a full window.
    fn install_quick_keys(&self, app: &adw::Application) {
        let open_full = gio::SimpleAction::new("open-full", None);
        let (weak, app) = (self.downgrade(), app.downgrade());
        open_full.connect_activate(move |_, _| {
            let Some(app) = app.upgrade() else { return };
            with(&weak, |this| {
                ViewerWindow::open(&app, &this.current_path(), Mode::Full);
                this.window.close();
            });
        });
        self.window.add_action(&open_full);

        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = self.downgrade();
        keys.connect_key_pressed(move |_, key, _, modifiers| {
            let Some(inner) = weak.upgrade() else { return glib::Propagation::Proceed };
            if inner.search_bar.is_search_mode() {
                return glib::Propagation::Proceed;
            }
            match quick_key_action(key, modifiers) {
                Some(QuickKey::Close) => inner.window.close(),
                Some(QuickKey::OpenFull) => {
                    let _ = WidgetExt::activate_action(&inner.window, "win.open-full", None);
                }
                None => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
        self.window.add_controller(keys);
    }

    fn connect_find(&self) {
        let Some(find) = self.view.find_controller() else { return };
        let options = (webkit::FindOptions::CASE_INSENSITIVE | webkit::FindOptions::WRAP_AROUND).bits();
        let f = find.downgrade();
        self.search_entry.connect_search_changed(move |entry| {
            let Some(f) = f.upgrade() else { return };
            let text = entry.text();
            if text.is_empty() {
                f.search_finish();
            } else {
                f.search(&text, options, 1000);
            }
        });
        let f = find.downgrade();
        self.search_entry.connect_activate(move |_| f.upgrade().into_iter().for_each(|f| f.search_next()));
        let f = find.downgrade();
        self.search_entry.connect_next_match(move |_| f.upgrade().into_iter().for_each(|f| f.search_next()));
        let f = find.downgrade();
        self.search_entry.connect_previous_match(move |_| f.upgrade().into_iter().for_each(|f| f.search_previous()));
        let f = find.downgrade();
        let bar = self.search_bar.downgrade();
        self.search_entry.connect_stop_search(move |_| {
            f.upgrade().into_iter().for_each(|f| f.search_finish());
            bar.upgrade().into_iter().for_each(|b| b.set_search_mode(false));
        });
        let count = self.search_count.downgrade();
        find.connect_found_text(move |_, n| {
            let label = if n == 1 { "1 match".to_string() } else { format!("{n} matches") };
            count.upgrade().into_iter().for_each(|c| c.set_label(&label));
        });
        let count = self.search_count.downgrade();
        find.connect_failed_to_find_text(move |_| count.upgrade().into_iter().for_each(|c| c.set_label("No matches")));
        let f = find.downgrade();
        let count = self.search_count.downgrade();
        self.search_bar.connect_search_mode_enabled_notify(move |bar| {
            if !bar.is_search_mode() {
                f.upgrade().into_iter().for_each(|f| f.search_finish());
                count.upgrade().into_iter().for_each(|c| c.set_label(""));
            }
        });
    }

    /// Opens the find bar, optionally with `text` searched for.
    pub fn find(&self, text: Option<&str>) {
        self.search_bar.set_search_mode(true);
        if let Some(text) = text {
            self.search_entry.set_text(text);
        }
        self.search_entry.grab_focus();
    }

    pub fn zoom(&self, change: Option<f64>) {
        let level = match change {
            Some(d) => ((self.view.zoom_level() + d) * 10.0).round() / 10.0,
            None => 1.0,
        };
        self.view.set_zoom_level(level.clamp(ZOOM_MIN, ZOOM_MAX));
    }

    fn install_actions(&self, app: &adw::Application) {
        let add = |name: &str, f: fn(&ViewerWindow)| {
            let a = gio::SimpleAction::new(name, None);
            let weak = self.downgrade();
            a.connect_activate(move |_, _| with(&weak, |this| f(&this)));
            self.window.add_action(&a);
        };
        add("find", |w| w.find(None));
        add("zoom-in", |w| w.zoom(Some(ZOOM_STEP)));
        add("zoom-out", |w| w.zoom(Some(-ZOOM_STEP)));
        add("zoom-reset", |w| w.zoom(None));
        add("print", |w| {
            webkit::PrintOperation::new(&w.view).run_dialog(Some(&w.window));
        });
        add("back", |w| w.go(true));
        add("forward", |w| w.go(false));
        add("outline", |w| {
            if w.outline_button.is_sensitive() {
                w.outline_button.popup();
            }
        });
        add("close", |w| w.window.close());
        app.set_accels_for_action("win.find", &["<Control>f"]);
        app.set_accels_for_action("win.zoom-in", &["<Control>plus", "<Control>equal", "<Control>KP_Add"]);
        app.set_accels_for_action("win.zoom-out", &["<Control>minus", "<Control>KP_Subtract"]);
        app.set_accels_for_action("win.zoom-reset", &["<Control>0", "<Control>KP_0"]);
        app.set_accels_for_action("win.print", &["<Control>p"]);
        app.set_accels_for_action("win.back", &["<Alt>Left"]);
        app.set_accels_for_action("win.forward", &["<Alt>Right"]);
        app.set_accels_for_action("win.outline", &["<Control><Shift>o"]);
        app.set_accels_for_action("win.close", &["<Control>w"]);
    }

    fn update_actions(&self) {
        let s = self.state.borrow();
        for (name, enabled) in [("back", s.history.can_back()), ("forward", s.history.can_forward())] {
            if let Some(a) = self.window.lookup_action(name).and_then(|a| a.downcast::<gio::SimpleAction>().ok()) {
                a.set_enabled(enabled);
            }
        }
    }

    fn go(&self, back: bool) {
        let weak = self.downgrade();
        self.with_scroll(move |y| {
            with(&weak, |this| {
                let target = {
                    let mut s = this.state.borrow_mut();
                    s.history.set_scroll(y);
                    let entry = if back { s.history.back() } else { s.history.forward() };
                    entry.map(|e| e.scroll_y)
                };
                if let Some(y) = target {
                    {
                        let mut s = this.state.borrow_mut();
                        s.scroll_y = y;
                        s.after_load = Some(AfterLoad::ScrollY(y));
                    }
                    this.show_current();
                }
            })
        });
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickKey {
    Close,
    OpenFull,
}

/// What a key does in the quick view. Lock keys (Caps Lock, Num Lock) don't count as modifiers.
pub fn quick_key_action(key: gdk::Key, modifiers: gdk::ModifierType) -> Option<QuickKey> {
    let held = gdk::ModifierType::CONTROL_MASK
        | gdk::ModifierType::ALT_MASK
        | gdk::ModifierType::SHIFT_MASK
        | gdk::ModifierType::SUPER_MASK
        | gdk::ModifierType::META_MASK;
    if modifiers.intersects(held) {
        return None;
    }
    match key {
        gdk::Key::Escape | gdk::Key::space => Some(QuickKey::Close),
        gdk::Key::Return | gdk::Key::KP_Enter => Some(QuickKey::OpenFull),
        _ => None,
    }
}

/// 900 × 700, or 80 % of the first monitor when that is smaller.
fn quick_size(window: &adw::ApplicationWindow) -> (i32, i32) {
    let monitor = WidgetExt::display(window)
        .monitors()
        .item(0)
        .and_then(|m| m.downcast::<gdk::Monitor>().ok())
        .map(|m| m.geometry());
    match monitor {
        Some(g) => (900.min(g.width() * 4 / 5), 700.min(g.height() * 4 / 5)),
        None => (900, 700),
    }
}

pub fn new_web_view() -> webkit::WebView {
    let view = webkit::WebView::new();
    if let Some(s) = WebViewExt::settings(&view) {
        // The app's own scripts run in WORLD; scripts in documents never run.
        s.set_enable_javascript(true);
        s.set_enable_javascript_markup(false);
        s.set_allow_file_access_from_file_urls(true);
        s.set_enable_developer_extras(false);
    }
    view
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_keys_ignore_caps_and_num_lock() {
        let locks = gdk::ModifierType::LOCK_MASK; // Caps Lock
        assert_eq!(quick_key_action(gdk::Key::Escape, locks), Some(QuickKey::Close));
        assert_eq!(quick_key_action(gdk::Key::space, gdk::ModifierType::empty()), Some(QuickKey::Close));
        assert_eq!(quick_key_action(gdk::Key::Return, locks), Some(QuickKey::OpenFull));
        assert_eq!(quick_key_action(gdk::Key::space, gdk::ModifierType::CONTROL_MASK), None);
        assert_eq!(quick_key_action(gdk::Key::Escape, gdk::ModifierType::SHIFT_MASK), None);
        assert_eq!(quick_key_action(gdk::Key::a, gdk::ModifierType::empty()), None);
    }
}

pub fn absolute(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir().map(|d| d.join(path)).unwrap_or_else(|_| path.to_path_buf())
        }
    })
}
