//! A viewer window: one document at a time, with back/forward through followed links, an outline
//! of the headings, light/dark following the desktop, and reload (`reload`, used on file changes).
use crate::shared;
use adw::prelude::*;
use gtk::{gdk, gio, glib};
use marky_core::history::History;
use marky_core::links::{classify, is_markdown, LinkAction};
use marky_core::page::{error_page, page, Theme};
use marky_core::paths::resolve_root_relative;
use marky_core::render::{decode_text, Heading};
use marky_core::settings::Settings;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use webkit::prelude::*;

/// Script world for the app's own JavaScript; document scripts never run (see `page`).
pub const WORLD: &str = "marky";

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
    /// Mermaid sources on the current page with no drawing yet.
    mermaid_pending: Vec<String>,
    /// Sources this window already asked to draw (failed ones are not asked again).
    mermaid_requested: std::collections::HashSet<String>,
    /// Watches the current document; replaced when the window shows another file.
    watcher: Option<(PathBuf, marky_core::watch::Watcher)>,
}

#[derive(Clone)]
pub struct ViewerWindow {
    pub window: adw::ApplicationWindow,
    pub view: webkit::WebView,
    title: adw::WindowTitle,
    outline: gtk::ListBox,
    outline_button: gtk::MenuButton,
    state: Rc<RefCell<State>>,
}

impl ViewerWindow {
    pub fn open(app: &adw::Application, path: &Path) -> ViewerWindow {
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

        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&header);
        toolbar.set_content(Some(&view));

        let window = adw::ApplicationWindow::builder().application(app).default_width(980).default_height(900).content(&toolbar).build();

        let state = Rc::new(RefCell::new(State {
            history: History::new(path.clone()),
            base_uri: String::new(),
            headings: Vec::new(),
            after_load: None,
            mermaid_pending: Vec::new(),
            mermaid_requested: Default::default(),
            watcher: None,
        }));
        let this = ViewerWindow { window, view, title, outline, outline_button, state };
        this.install_actions(app);
        this.connect_signals();
        this.show_current();
        this.window.present();
        this
    }

    /// Shows `path`, adding it to the history (a followed link or a dropped file).
    pub fn show_path(&self, path: &Path, anchor: Option<String>) {
        let path = absolute(path);
        let this = self.clone();
        self.with_scroll(move |y| {
            {
                let mut s = this.state.borrow_mut();
                s.history.set_scroll(y);
                s.history.visit(path);
                s.after_load = anchor.map(AfterLoad::Anchor);
            }
            this.show_current();
        });
    }

    /// Renders the current document again, keeping the scroll position.
    pub fn reload(&self) {
        if std::env::var_os("MARKY_DEBUG").is_some() {
            eprintln!("marky: reload {}", self.current_path().display());
        }
        let this = self.clone();
        self.with_scroll(move |y| {
            this.state.borrow_mut().after_load = Some(AfterLoad::ScrollY(y));
            this.show_current();
        });
    }

    pub fn current_path(&self) -> PathBuf {
        self.state.borrow().history.current().path.clone()
    }

    fn show_current(&self) {
        let path = self.current_path();
        let theme = if adw::StyleManager::default().is_dark() { Theme::Dark } else { Theme::Light };
        let settings = Settings::load();
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let (html, title, headings, pending) = match read_document(&path) {
            Ok(text) => {
                let out = shared::render(&text, &settings);
                let html = resolve_root_relative(&out.html, &path);
                let title = out.title.clone().unwrap_or_else(|| name.clone());
                (page(&html, &title, &settings, theme), title, out.headings, out.mermaid_pending)
            }
            Err(message) => (error_page(&message, theme), name.clone(), Vec::new(), Vec::new()),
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
        }
        self.update_actions();
        self.watch(&path);
        self.view.load_html(&html, Some(&base_uri));
    }

    /// Reloads on changes to `path` (keeps the existing watcher when it's the same file).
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
        // The window is held weakly so a closed window's watcher loop ends.
        let weak = self.window.downgrade();
        let this = self.clone();
        glib::spawn_future_local(async move {
            while rx.recv().await.is_ok() {
                if weak.upgrade().is_none() {
                    break;
                }
                this.reload();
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
        let this = self.clone();
        crate::mermaid::draw(&self.view, sources, move |results| {
            shared::with_renderer(|r| r.store_mermaid(&results));
            this.reload();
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
        let this = self.clone();
        self.view.connect_load_changed(move |view, event| {
            if event != webkit::LoadEvent::Finished {
                return;
            }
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

        let this = self.clone();
        self.view.connect_decide_policy(move |_, decision, kind| this.decide_policy(decision, kind));

        let this = self.clone();
        self.outline.connect_row_activated(move |_, row| {
            let id = this.state.borrow().headings.get(row.index() as usize).map(|h| h.id.clone());
            if let Some(id) = id {
                this.scroll_to_anchor(&id);
            }
            this.outline_button.popdown();
        });

        let this = self.clone();
        let handler = adw::StyleManager::default().connect_dark_notify(move |_| this.reload());
        let handler = RefCell::new(Some(handler));
        self.window.connect_destroy(move |_| {
            if let Some(h) = handler.borrow_mut().take() {
                adw::StyleManager::default().disconnect(h);
            }
        });

        let drop = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
        let this = self.clone();
        drop.connect_drop(move |_, value, _, _| {
            let Ok(list) = value.get::<gdk::FileList>() else { return false };
            match list.files().iter().filter_map(|f| f.path()).find(|p| is_markdown(p)) {
                Some(path) => {
                    this.show_path(&path, None);
                    true
                }
                None => false,
            }
        });
        self.view.add_controller(drop);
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

    fn install_actions(&self, app: &adw::Application) {
        let back = gio::SimpleAction::new("back", None);
        let this = self.clone();
        back.connect_activate(move |_, _| this.go(true));
        let forward = gio::SimpleAction::new("forward", None);
        let this = self.clone();
        forward.connect_activate(move |_, _| this.go(false));
        let outline = gio::SimpleAction::new("outline", None);
        let this = self.clone();
        outline.connect_activate(move |_, _| {
            if this.outline_button.is_sensitive() {
                this.outline_button.popup();
            }
        });
        let close = gio::SimpleAction::new("close", None);
        let window = self.window.clone();
        close.connect_activate(move |_, _| window.close());
        for a in [&back, &forward, &outline, &close] {
            self.window.add_action(a);
        }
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
        let this = self.clone();
        self.with_scroll(move |y| {
            let target = {
                let mut s = this.state.borrow_mut();
                s.history.set_scroll(y);
                let entry = if back { s.history.back() } else { s.history.forward() };
                entry.map(|e| e.scroll_y)
            };
            if let Some(y) = target {
                this.state.borrow_mut().after_load = Some(AfterLoad::ScrollY(y));
                this.show_current();
            }
        });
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

/// The document's text, or a message saying why it can't be shown.
pub fn read_document(path: &Path) -> Result<String, String> {
    let shown = path.display();
    if path.is_dir() {
        return Err(format!("{shown} is a folder, not a Markdown file."));
    }
    let bytes = std::fs::read(path).map_err(|e| {
        let reason = match e.kind() {
            std::io::ErrorKind::NotFound => "the file doesn't exist".to_string(),
            std::io::ErrorKind::PermissionDenied => "you don't have permission to read it".to_string(),
            _ => e.to_string().split(" (os error").next().unwrap_or_default().to_lowercase(),
        };
        format!("Can't open {shown}: {reason}.")
    })?;
    if bytes.iter().take(8192).any(|&b| b == 0) && !bytes.starts_with(&[0xFF, 0xFE]) && !bytes.starts_with(&[0xFE, 0xFF]) {
        return Err(format!("{shown} isn't a text file."));
    }
    Ok(decode_text(&bytes))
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
