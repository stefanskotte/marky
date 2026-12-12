# Marky for Linux, stage 1 (viewer + quick view) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Linux Marky that opens Markdown files rendered exactly like the Mac app, with thumbnails and a quick-view window reachable from Nautilus and Dolphin.

**Architecture:** A Cargo workspace in `linux/`: `marky-core` (no widgets: renders Markdown by running the shared `Shared/Resources/*.js` in a JavaScriptCore context, builds the page, resolves paths, reads settings) and `marky` (GTK4/libadwaita app: viewer windows, quick view, thumbnailer mode, file-manager integration). Mermaid is drawn inside the viewer's WebKitGTK view in an isolated script world. Everything builds, runs and is screenshotted in Docker on the Mac.

**Tech Stack:** Rust (stable), gtk4-rs 0.9+, libadwaita-rs, webkit6 (WebKitGTK 6.0), javascriptcore6, notify (file watching), serde + toml, cargo-deb, cargo-generate-rpm, Docker (Ubuntu 24.04 image, Xvfb, ImageMagick `import`, bubblewrap).

**Spec:** `docs/superpowers/specs/2026-12-12-marky-linux-design.md`

## Global Constraints

- Toolkit: Rust, GTK4, WebKitGTK 6.0 (`webkitgtk-6.0`), libadwaita. No Electron, Qt WebEngine, bundled Chromium or bundled WebKit.
- Targets: GTK 4.12+ and WebKitGTK 6.0 — Ubuntu 24.04+, Debian 13+, Fedora 40+, Arch. x86_64 first.
- Renderer: use `Shared/Resources` as-is (markdown-it, plugins, highlight.js, `render.js`, `markdown.css`, `github.css`, `wavedrom.min.js`) and `Marky/Resources/mermaid.min.js`. Any change to `render.js` must keep the Mac app rendering identically (build the Mac app and open `Samples/Welcome.md`, `Samples/WaveDrom.md`, `Samples/Mermaid.md` to check).
- WaveDrom and Mermaid load only when the document contains such a block.
- Security: no document JavaScript ever runs (`enable-javascript-markup = false` plus the Mac CSP `script-src 'none'`); Mermaid `securityLevel: "strict"`; the WebView navigates only to pages the app loads itself.
- Start-up: content on screen < 300 ms warm for `README.md`; quick view no slower.
- Settings live in `$XDG_CONFIG_HOME/marky/settings.toml` (default `~/.config/marky/settings.toml`); missing file = defaults (GitHub style, code highlighting on, smart typography on).
- One process per user (`adw::Application`, id `dk.enhance_it.Marky`, default unique D-Bus name); exits when its last window closes.
- Every change that touches rendering is checked with `linux/dev.sh shots` (viewer, quick view, thumbnail; light and dark) before it is committed.
- Releases: tag `linux-v<version>` on the same GitHub repo, created with `gh release create ... --latest=false` so the Mac release stays "latest"; `scripts/publish-release.sh` and `appcast.xml` are not touched.
- No Claude attribution in commits. The repo is public.

## Review Focus

1. **A path that doesn't exist or isn't Markdown** (`marky nope.md`, a directory, a binary file): window shows a readable error page, no crash; `--thumbnail` exits non-zero without writing. → Task 2 and Task 5 tests.
2. **Documents with raw HTML that tries to run script** (`<script>`, `onerror=`, `javascript:` links): nothing runs, `javascript:` links do nothing. → Task 3 test + Task 5 navigation policy test.
3. **Non-UTF-8 files** (UTF-16 with BOM, Latin-1): rendered, not refused (Mac decodes UTF-8 → UTF-16 → lossy UTF-8). → Task 2 test.
4. **File saved by replacing it** (editor writes temp file + rename) and **file deleted then recreated**: reload keeps scroll and keeps watching. → Task 7 tests.
5. **Second launch while Marky runs** (`marky a.md` then `marky b.md`, `marky --quick c.md`): opens in the running process, no second process stays. → Task 9 test.

---

### Task 1: Workspace, Docker environment and the screenshot harness

**Files:**
- Create: `linux/Cargo.toml` (workspace: `core`, `app`), `linux/core/Cargo.toml`, `linux/core/src/lib.rs`, `linux/app/Cargo.toml`, `linux/app/src/main.rs`
- Create: `linux/Dockerfile`, `linux/dev.sh`, `linux/.gitignore` (`target/`, `shots/`)

**Interfaces:**
- Produces: `linux/dev.sh build|test|run <args>|shots|shell` (runs in the Docker image `marky-linux-dev`, repo mounted at `/src`, cargo cache in a named volume). `shots` writes PNGs to `linux/shots/`.

- [ ] **Step 1:** Dockerfile from `ubuntu:24.04` with `build-essential pkg-config libgtk-4-dev libadwaita-1-dev libwebkitgtk-6.0-dev libjavascriptcoregtk-6.0-dev xvfb imagemagick bubblewrap dbus-x11 nautilus dolphin fonts-dejavu fonts-noto-color-emoji`, rustup stable, `cargo-deb`, `cargo-generate-rpm`.
- [ ] **Step 2:** `app/src/main.rs`: an `adw::Application` that opens a window with a `webkit6::WebView` showing `<h1>hello</h1>`.
- [ ] **Step 3:** `dev.sh shots` starts `Xvfb :99`, a session D-Bus (`dbus-run-session`), runs the binary, waits for the window, `import -window root linux/shots/hello.png`, kills the app by its PID.
- [ ] **Step 4:** Run `linux/dev.sh build && linux/dev.sh shots`. Expected: `linux/shots/hello.png` shows "hello". Open it with Read to confirm.
- [ ] **Step 5:** Commit `Linux: Cargo workspace, Docker dev image, screenshot harness`.

### Task 2: marky-core render (shared JavaScript in JavaScriptCore)

**Files:**
- Create: `linux/core/src/render.rs`, `linux/core/src/resources.rs`, `linux/core/tests/render.rs`

**Interfaces:**
- Produces:
  - `pub struct Heading { pub level: u8, pub text: String, pub id: String }`
  - `pub struct Output { pub html: String, pub headings: Vec<Heading>, pub title: Option<String>, pub mermaid_pending: Vec<String> }`
  - `pub struct RenderOptions { pub highlight: bool, pub typographer: bool }` (Default: both true)
  - `pub struct Renderer` with `Renderer::new() -> Result<Renderer, RenderError>`, `fn render(&mut self, markdown: &str, opts: &RenderOptions) -> Output`, `fn store_mermaid(&mut self, results: &HashMap<String, MermaidResult>)` where `pub enum MermaidResult { Svg { svg: String, width: u32, height: u32 }, Error(String) }`
  - `pub fn decode_text(bytes: &[u8]) -> String` (UTF-8, then UTF-16 with BOM, then lossy UTF-8)
  - `resources::script(name: &str) -> &'static str` — files embedded with `include_str!` from `../../Shared/Resources` and `../../Marky/Resources/mermaid.min.js`.

- [ ] **Step 1: Failing tests** in `tests/render.rs`:
  - `renders_heading_and_outline`: `render("# Hi\n\n## Sub")` → `title == Some("Hi")`, headings ids `["hi", "sub"]`, html contains `<h1 id="hi">`.
  - `highlights_code`: fenced ` ```rust\nfn main(){}\n``` ` → html contains `hljs`.
  - `task_list_footnote_emoji`: `- [x] done`, `a[^1]\n\n[^1]: n`, `:tada:` → contains `type="checkbox"`, `footnote`, `🎉`.
  - `wavedrom_loads_only_when_needed`: a plain document leaves `globalThis.markyWaveDrom` undefined in the context; a ` ```wavedrom ` block renders `<div class="wavedrom">` with `data:image/svg+xml`.
  - `mermaid_pending_then_stored`: ` ```mermaid\nflowchart LR\nA-->B\n``` ` → `mermaid_pending == ["flowchart LR\nA-->B\n"]`; after `store_mermaid` with an `Svg`, a second render has an empty `mermaid_pending` and html contains `class="mermaid"`.
  - `decode_text_utf16_and_latin1`: UTF-16LE with BOM of `"# Å"` → `"# Å"`; bytes `[0x23, 0x20, 0xC5]` → string starting `"# "` (lossy, no panic).
  - `bad_render_falls_back_to_pre`: if `markyRender` throws (simulate by rendering with a context missing `markdownit` via a test-only constructor), output html is `<pre>` with escaped source — same as Mac.
- [ ] **Step 2:** Run `linux/dev.sh test -p marky-core`. Expected: FAIL (not defined).
- [ ] **Step 3:** Implement with `javascriptcore6::Context`; evaluate in Mac order: `markdown-it.min`, `markdown-it-footnote.min`, `markdown-it-emoji.min`, `highlight.min`, `render`. Call `markyRender(src, {highlight, typographer})`, parse the JSON with serde. WaveDrom evaluated lazily when the source contains `wavedrom` (case-insensitive), as Mac's `loadWaveDromIfNeeded`. `store_mermaid` calls `markyMermaidStore` with `{source: {svg,width,height}|{error}}`.
- [ ] **Step 4:** Run tests. Expected: PASS. Also time `Renderer::new()` + one render of `README.md` in a test printed with `--nocapture`; note the number in the commit message.
- [ ] **Step 5:** Commit `Linux core: shared JavaScript renderer in JavaScriptCore`.

### Task 3: marky-core page, paths and settings

**Files:**
- Create: `linux/core/src/page.rs`, `linux/core/src/paths.rs`, `linux/core/src/settings.rs`, `linux/core/tests/page.rs`, `linux/core/tests/paths.rs`, `linux/core/tests/settings.rs`

**Interfaces:**
- Produces:
  - `pub enum Theme { Light, Dark }`
  - `pub fn page(body: &str, title: &str, settings: &Settings, theme: Theme) -> String` — same structure as Mac `MarkdownRenderer.page` (CSP meta identical to Mac's `contentSecurityPolicy`, `markdown.css`, `github.css`, `<html data-theme="light|dark" class="gh">`, `<article id="content" class="markdown-body">` when style is GitHub).
  - `pub fn resolve_root_relative(html: &str, document: &Path) -> String` and `pub fn roots(document: &Path) -> Vec<PathBuf>` — port of `Shared/RootRelativePaths.swift` (git root, else the folder and its parents up to `$HOME`, max 20).
  - `pub struct Settings { pub style: Style, pub highlight: bool, pub typographer: bool }`, `pub enum Style { Github, Marky }`, `Settings::load() -> Settings` (from `$XDG_CONFIG_HOME/marky/settings.toml`, defaults on missing/invalid file, never panics), `Settings::render_options(&self) -> RenderOptions`.
  - `pub fn error_page(message: &str, theme: Theme) -> String`

- [ ] **Step 1: Failing tests:**
  - `page_has_csp_and_theme`: `page("<p>x</p>", "T", &Settings::default(), Theme::Dark)` contains `script-src 'none'`, `data-theme="dark"`, `class="markdown-body"`, `<title>T</title>`; title `"<b>"` is escaped.
  - `script_in_markdown_stays_inert`: rendered + paged `<script>alert(1)</script>` still under CSP `script-src 'none'` (assert CSP present; the runtime check is in Task 5).
  - `root_relative_rewritten_to_git_root`: temp dir with `.git`, `img/a.png`, `docs/x.md` containing `<img src="/img/a.png">` → src becomes `<root>/img/a.png`; an existing absolute path `/etc/hostname` is left alone.
  - `settings_defaults_and_bad_file`: missing file → defaults; file with `style = "marky"\nhighlight = false` → parsed; invalid TOML → defaults.
- [ ] **Step 2:** Run `linux/dev.sh test -p marky-core`. Expected: FAIL.
- [ ] **Step 3:** Implement (port Swift logic; `regex` crate for the `src|href="/…"` pattern from `RootRelativePaths.swift`).
- [ ] **Step 4:** Run tests. Expected: PASS.
- [ ] **Step 5:** Commit `Linux core: page template, root-relative paths, settings file`.

### Task 4: Thumbnailer spike and thumbnailer

**Files:**
- Create: `linux/app/src/thumbnail.rs`, `linux/data/marky.thumbnailer`, `linux/tests/thumbnail-bwrap.sh`

**Interfaces:**
- Consumes: `Renderer`, `page`, `Settings` (Tasks 2–3).
- Produces: `marky --thumbnail <input> <output.png> <size>` — exit 0 and a PNG with longest side `size` px, or exit 1 and no file. `marky.thumbnailer`: `TryExec=marky`, `Exec=marky --thumbnail %i %o %s`, `MimeType=text/markdown;text/x-markdown;`.

- [ ] **Step 1: Spike:** implement `--thumbnail` as an offscreen `gtk::Window` (never presented, or `gtk::Window` with `set_visible(false)` and an offscreen render via `WebView::snapshot` / `webkit6::WebView::snapshot(SnapshotRegion::Visible, …)`), page width 860 px, light theme, top 860×1100 region scaled to `size`.
- [ ] **Step 2:** `linux/tests/thumbnail-bwrap.sh` runs it the way GNOME does (copy the bwrap invocation from glib/gnome-desktop's `gnome-desktop-thumbnail-script.c`: no network, read-only `/usr`, input bind, output dir bind, **no display**). Run for `Samples/Welcome.md`.
- [ ] **Step 3: Decide:** if a PNG comes out inside bwrap, keep it. If WebKit can't run there, implement the fallback in the same file: `cairo` + `pango` draw the first heading (bold) and the next ~20 lines of plain text on a white page; write in `README.md` (Linux section) that GNOME thumbnails are plain text. Either way record the result in the commit message.
- [ ] **Step 4:** Tests: `thumbnail_writes_png` (size 256 → PNG ≤ 256×256, non-empty), `thumbnail_missing_file_fails` (exit 1, no output file). Run `linux/dev.sh test -p marky` and the bwrap script. Expected: PASS; view `linux/shots/thumb-welcome.png` with Read.
- [ ] **Step 5:** Commit `Linux: thumbnailer (<WebKit|text fallback> under bubblewrap)`.

### Task 5: Viewer window — page, outline, links, back/forward

**Files:**
- Create: `linux/app/src/window.rs`, `linux/app/src/history.rs`, `linux/app/src/links.rs`, `linux/app/tests/history.rs`, `linux/app/tests/links.rs`
- Modify: `linux/app/src/main.rs`

**Interfaces:**
- Consumes: `Renderer`, `page`, `resolve_root_relative`, `Settings`, `error_page`.
- Produces:
  - `pub struct History { … }` with `visit(path: PathBuf)`, `back() -> Option<&Entry>`, `forward() -> Option<&Entry>`, `current() -> &Entry`, `set_scroll(y: f64)`, `can_back()`, `can_forward()`; `pub struct Entry { pub path: PathBuf, pub scroll_y: f64 }`.
  - `pub enum LinkAction { ScrollTo(String), OpenDocument(PathBuf, Option<String>), External(String), Ignore }` and `pub fn classify(uri: &str, current: &Path) -> LinkAction` (`#id` → ScrollTo; relative/`file://` to `.md`/`.markdown`/`.mdown`/`.mkd` → OpenDocument with fragment; `http(s)`/`mailto` → External; `javascript:` and everything else → Ignore).
  - `pub struct ViewerWindow` with `ViewerWindow::open(app: &adw::Application, path: &Path) -> ViewerWindow`, `fn show_path(&self, path: &Path, push_history: bool)`, `fn reload(&self)` (Task 7 uses it).

- [ ] **Step 1: Failing tests:** `history_back_forward_keeps_scroll` (visit a, set_scroll 120, visit b, back → a with 120, forward → b, visit c clears forward); `classify_links` (cases above, including `javascript:alert(1)` → Ignore, `../x.md#part` → OpenDocument(abs path, Some("part"))).
- [ ] **Step 2:** Run tests. Expected: FAIL.
- [ ] **Step 3:** Implement. WebView: `Settings` with `enable_javascript = true`, `enable_javascript_markup = false`, `allow_file_access_from_file_urls = true`; load with `load_html(page, Some("file:///<dir>/"))`. `decide-policy`: allow only the app's own loads; route clicks through `classify` (External → `gtk::UriLauncher`). Header bar: Back/Forward buttons (Alt+Left/Right), outline button opening a `gtk::Popover` list of headings (indent by level); clicking scrolls via `evaluate_javascript` in world `"marky"`: `document.getElementById(id).scrollIntoView()`. Theme from `adw::StyleManager::is_dark()`, re-render on `notify::dark`. Window title = document title or file name. A `gtk::DropTarget` for files: dropping a Markdown file shows it (pushes history). Errors (missing, directory, unreadable) → `error_page`.
- [ ] **Step 4:** Run tests (PASS), then `linux/dev.sh shots` extended with `Samples/Welcome.md` light + dark (`ADW_DEBUG_COLOR_SCHEME=prefer-dark`) and a file with `<img src=x onerror=...>`/`<script>` that would change the title if it ran → screenshot shows title unchanged. Compare with the Mac rendering of the same samples (Mac screenshots in `docs/screenshots/` or by building the Mac app).
- [ ] **Step 5:** Commit `Linux: viewer window with outline, links and back/forward`.

### Task 6: Mermaid in the viewer's isolated world

**Files:**
- Create: `linux/app/src/mermaid.rs`
- Modify: `linux/app/src/window.rs`

**Interfaces:**
- Consumes: `Output::mermaid_pending`, `Renderer::store_mermaid`, `MermaidResult`.
- Produces: `pub async fn draw(view: &webkit6::WebView, sources: &[String]) -> HashMap<String, MermaidResult>` — loads `mermaid.min.js` + the Mac helper (copy `MermaidRenderer.swift`'s `helper` string verbatim) into script world `"marky"` once per view, then calls `markyMermaid(source, id)` per source.

- [ ] **Step 1:** In `window.rs`, after showing a page with non-empty `mermaid_pending`: `draw`, `store_mermaid`, re-render keeping scroll (same as reload). Sources already requested for this window are not requested again (Mac `mermaidRequested`).
- [ ] **Step 2:** `linux/dev.sh shots` with `Samples/Mermaid.md` light + dark, viewer and quick view (after Task 9; until then viewer only). Expected: 9 diagrams drawn, the broken one stays code with the red note. View the PNGs with Read.
- [ ] **Step 3:** Confirm document scripts still can't run (Task 5 hostile file shot unchanged) and `mermaid.min.js` is not evaluated for `Samples/Welcome.md` without Mermaid (log line under `MARKY_DEBUG=1`).
- [ ] **Step 4:** Commit `Linux: Mermaid diagrams drawn in the viewer's isolated script world`.

### Task 7: Reload on change keeping the scroll position

**Files:**
- Create: `linux/app/src/watch.rs`, `linux/app/tests/watch.rs`
- Modify: `linux/app/src/window.rs`

**Interfaces:**
- Produces: `pub struct Watcher` with `Watcher::new(path: &Path, on_change: impl Fn() + 'static) -> Watcher` (watches the parent directory with `notify`, filters to the file name, debounces 100 ms, survives rename-replace and delete-then-create); dropping it stops watching. The window keeps one `Watcher` for `History::current()` and replaces it on navigation.

- [ ] **Step 1: Failing tests:** `change_in_place_fires`, `replace_by_rename_fires_and_keeps_watching` (write tmp, rename over, then change again → 2 events), `delete_then_create_fires`, `other_files_ignored`.
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement; on change the window reads scroll (`window.scrollY` via world `"marky"`), re-renders, restores it.
- [ ] **Step 4:** Run tests; then a shot sequence: open a long sample, scroll down (`evaluate_javascript` in the harness), append a line to the file, shot shows same position. Expected: PASS.
- [ ] **Step 5:** Commit `Linux: reload on change, keeping the scroll position`.

### Task 8: Find, zoom, print

**Files:**
- Modify: `linux/app/src/window.rs`

- [ ] **Step 1:** Ctrl+F: a `gtk::SearchBar` driving `webkit6::FindController` (Enter/Shift+Enter next/previous, Esc closes). Ctrl+Plus/Minus/0: `WebView::set_zoom_level` (0.5–3.0, steps of 0.1), kept per window. Ctrl+P: `webkit6::PrintOperation::run_dialog`. Ctrl+W closes the window.
- [ ] **Step 2:** Shots: find "Mermaid" in `Samples/Welcome.md` highlighted; zoom 1.5. View with Read.
- [ ] **Step 3:** Commit `Linux: find, zoom and print`.

### Task 9: Single instance and the quick view window

**Files:**
- Create: `linux/app/src/quick.rs`, `linux/app/src/cli.rs`, `linux/app/tests/cli.rs`
- Modify: `linux/app/src/main.rs`

**Interfaces:**
- Produces:
  - `pub enum Command { Open(Vec<PathBuf>), Quick(PathBuf), Thumbnail { input: PathBuf, output: PathBuf, size: u32 }, InstallIntegration, Help }` and `pub fn parse(args: &[String]) -> Result<Command, String>`.
  - Quick view: `QuickWindow::open(app, path)` — undecorated, 900×700 (or 80 % of the monitor if smaller), centred; same rendering (incl. Mermaid); Esc or Space closes; Enter or an "Open in Marky" button opens a `ViewerWindow` and closes the quick view.
- [ ] **Step 1: Failing tests:** `parse` cases (`a.md b.md`, `--quick a.md`, `--thumbnail i o 256`, `--install-file-manager-integration`, unknown flag → Err) and `second_launch_uses_running_instance` (start `marky a.md` under the harness, run `marky --quick b.md`, assert one `marky` process and two windows via `xdotool search --name` or the app's `MARKY_DEBUG` window count log).
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement: `--thumbnail` runs without registering the application (no D-Bus, Task 4 path); `Open`/`Quick` go through `ApplicationFlags::HANDLES_OPEN | HANDLES_COMMAND_LINE` so the primary instance opens the window. Keep the `Renderer` per process (warm after the first window).
- [ ] **Step 4:** Run tests; shots of `--quick` for Welcome/WaveDrom/Mermaid, light and dark; measure cold start of `--quick README.md` (time to first `load-changed::finished`) and record it. Expected: PASS, < 300 ms warm, number noted.
- [ ] **Step 5:** Commit `Linux: single instance and quick view window`.

### Task 10: File-manager integration and desktop files

**Files:**
- Create: `linux/data/dk.enhance_it.Marky.desktop`, `linux/data/marky-quickview.desktop` (Dolphin service menu), `linux/data/icons/` (from `Marky/Assets.xcassets` app icon, 64/128/256/512 PNG + scalable if available), `linux/app/src/integration.rs`, `linux/app/tests/integration.rs`

**Interfaces:**
- Produces: `pub fn install_nautilus(home: &Path) -> io::Result<()>` writing `~/.local/share/nautilus/scripts/Quick view (Marky)` (`#!/bin/sh` → `exec marky --quick "$1"`, mode 755) and adding `<accel> Quick view (Marky)` to `~/.config/nautilus/scripts-accels` (`space` first if it works, else `<Control>space`; keep other lines; idempotent).
- [ ] **Step 1: Failing tests:** `install_nautilus_idempotent` (run twice → one script, one accel line, existing accels kept).
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement. `.desktop`: `MimeType=text/markdown;text/x-markdown;`, `Exec=marky %F`. Dolphin service menu: `ServiceTypes=KonqPopupMenu/Plugin`, `MimeType=text/markdown;`, action `Exec=marky --quick %f`, name "Quick view". First viewer launch asks once (an `adw::Toast`/dialog with "Add Quick view to Files") when Nautilus is installed and the script is absent; the answer is stored as `asked_integration = true` in `settings.toml`.
- [ ] **Step 4:** In Docker: run Nautilus under Xvfb, install integration, check whether Space reaches the script or Sushi (screenshot). Set the accel accordingly; same for Dolphin service menu (screenshot of the context menu). Record the outcome in `README.md`.
- [ ] **Step 5:** Commit `Linux: desktop file, Nautilus quick view script and shortcut, Dolphin service menu`.

### Task 11: Packaging, README and first release

**Files:**
- Modify: `linux/app/Cargo.toml` (`[package.metadata.deb]`, `[package.metadata.generate-rpm]`), `README.md` (Linux section: install, quick view, thumbnails, build in Docker), `linux/dev.sh` (`package`)
- Create: `scripts/publish-linux-release.sh`

- [ ] **Step 1:** Packages install `/usr/bin/marky`, `/usr/share/applications/dk.enhance_it.Marky.desktop`, icons under `/usr/share/icons/hicolor/`, `/usr/share/thumbnailers/marky.thumbnailer`, `/usr/share/kio/servicemenus/marky-quickview.desktop`, licences (`Shared/Resources/THIRD-PARTY-LICENSES.txt`, `Marky/Resources/THIRD-PARTY-LICENSES-MERMAID.txt`). Deps: `libgtk-4-1, libadwaita-1-0, libwebkitgtk-6.0-4, libjavascriptcoregtk-6.0-1` (rpm: `gtk4, libadwaita, webkitgtk6.0`). Also `marky-<ver>-x86_64.tar.gz` with an `install.sh` to `~/.local`.
- [ ] **Step 2:** Verify in clean `ubuntu:24.04` and `fedora:40` containers: install the package, run `marky --thumbnail Samples/Welcome.md /tmp/t.png 256`, viewer + quick view shots. Expected: all produce output; view PNGs.
- [ ] **Step 3:** `scripts/publish-linux-release.sh <version> <notes.md>`: runs `linux/dev.sh package`, tags `linux-v<version>`, pushes, `gh release create linux-v<version> --latest=false --prerelease` with the .deb/.rpm/.tar.gz. Does not touch `appcast.xml`.
- [ ] **Step 4:** Hand to the user for the GNOME + KDE desktop check. Release `linux-v1.0.0` only after their OK (then without `--prerelease`).
- [ ] **Step 5:** Commit `Linux: packages, README, release script`.
