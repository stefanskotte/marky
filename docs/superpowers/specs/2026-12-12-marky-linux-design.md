# Marky for Linux — design

Date: 2026-12-12. Status: approaches chosen with the user; reviewed by a builder; awaiting the user's approval.

## Why

Marky (macOS) has become popular and users have asked for a Linux version. The Linux version keeps
Marky's principles: small, fast to start, light on memory, no bloat, and a quick view of Markdown files
from the file manager without opening a full app.

## What it is

A Markdown viewer for Linux desktops that renders exactly like Marky on macOS (same renderer, same
CSS), plus a quick view usable from Nautilus (GNOME) and Dolphin (KDE), and rendered thumbnails in any
file manager that follows the freedesktop thumbnail standard.

Built in two stages:

- **Stage 1 (this design):** viewer + quick view. Ship it, get it solid.
- **Stage 2 (later, own design):** parity with the Mac app: tabs, Files sidebar, settings, Export for
  GitHub, and an auto-updater (backlog, user request 2026-12-13: Linux updates itself like Sparkle
  does on Mac; how depends on the install route — .deb/.rpm repository, AppImage update info, or
  in-app download of the GitHub release). Not designed here, but stage 1 must not block it (see Structure).

## Goals (stage 1)

1. Open a `.md` file (command line, file manager "Open with", drag onto the window) and show it
   rendered: GitHub style, syntax highlighting, task lists, footnotes, emoji, WaveDrom, Mermaid, local
   images (relative and root-relative paths, same rules as the Mac app), light and dark following the
   desktop's colour scheme.
2. One window per document, with Back/Forward (Alt+Left/Right and header buttons) through followed
   links, each entry remembering its scroll position, as on Mac; the watched file follows the current
   entry. Outline of the headings (a collapsible side panel or popover; builder's
   call), clicking scrolls to the heading. Links: in-page anchors scroll; links to other `.md` files open
   them in the same window; web links open in the default browser.
3. Reload automatically when the file changes on disk, keeping the scroll position (also when editors
   save by replacing the file).
4. Find in page (Ctrl+F), zoom (Ctrl +/−/0), print / save as PDF (Ctrl+P), Ctrl+W / Esc-free close.
5. Quick view:
   - **Thumbnails:** a freedesktop thumbnailer (`/usr/share/thumbnailers/marky.thumbnailer`) that
     renders the top of the page as a PNG for `text/markdown`.
   - **Quick view window:** `marky --quick <file>`: a small borderless/undecorated window, centred,
     showing the rendered file; Esc or Space closes it; a button/shortcut ("Open in Marky") opens it in
     a full window. Starts as fast as possible.
   - **Nautilus:** a script "Quick view" in `~/.local/share/nautilus/scripts` (installed per user by
     `marky --install-file-manager-integration`, since packages can't write to home), with a keyboard
     shortcut via `~/.config/nautilus/scripts-accels`. Try binding Space for it; if Nautilus/Sushi keeps
     Space, use Ctrl+Space. Record the result in the README.
   - **Dolphin:** a service menu (`/usr/share/kio/servicemenus/marky-quickview.desktop`) with "Quick
     view" for `text/markdown`.
6. Start-up target: window with content on screen in under 300 ms warm on a mid-range machine for a
   typical README; quick view at least as fast. Memory: as low as WebKitGTK allows; no bundled browser.

## Non-goals (stage 1)

- Tabs, Files sidebar, settings window, Export for GitHub, auto-update (stage 2).
- Editing. Remote images/network access beyond what the Mac app does (it shows remote images; keep that).
- Taking over Nautilus's Space previewer (Sushi's D-Bus name) — rejected, fragile.
- Upstreaming Markdown support into Sushi — possible later extra, not part of this work.
- Windows. X11-only hacks. Snap.

## Anti-goals

- Electron, Qt WebEngine or any bundled Chromium. Shipping its own copy of WebKit.
- A second Markdown renderer: the Linux app must use `Shared/Resources` as-is so both platforms render
  identically and a renderer fix lands on both. Changes to `render.js` must keep the Mac app working.
- Slow start because Mermaid/WaveDrom load eagerly: they load only when a document has such a block
  (as on Mac).

## Constraints

- Language/toolkit: Rust, GTK4 (gtk4-rs), WebKitGTK 6.0 (webkit6 crate), libadwaita only if it costs
  nothing at start-up (builder's call).
- Targets: distributions with GTK 4.12+ and WebKitGTK 6.0: Ubuntu 24.04+, Debian 13+, Fedora 40+,
  Arch. x86_64 first; aarch64 if the build is free.
- Code lives in this repo under `linux/`, reading `Shared/Resources` at build time (embedded in the
  binary or installed to `/usr/share/marky/`; builder's call, measure start-up).
- Development happens on macOS: everything must build and run in Docker (a Linux image with
  GTK/WebKitGTK, Xvfb or a headless Wayland compositor, and a way to take screenshots). Quick view and
  thumbnails must be checked there on every change that touches rendering — same rule as Quick Look on
  Mac. A final check on a real GNOME and KDE desktop is done by the user before release.
- Same security stance as the Mac app: page JavaScript off for document content; the renderer runs in
  an isolated script world or a separate JavaScriptCore context; no navigation except the ones the app
  makes; Mermaid with `securityLevel: "strict"`.
- No Claude attribution in commits. Repo is public.

## Approaches considered

**Toolkit** (decided with the user):

1. GTK4 + WebKitGTK in Rust — **chosen**. Runs the existing JavaScript renderer unchanged, same engine
   family as macOS so CSS matches, WebKitGTK usually already installed on GNOME, fast and light.
2. Qt 6 + Qt WebEngine — best KDE fit, but Chromium-based and heavy; Qt without WebEngine can't run
   the renderer. Rejected.
3. Tauri — quick to build but uses the same WebKitGTK with a weaker native shell. Rejected.
4. Electron — rejected (bloat).

**Quick view in Nautilus** (decided with the user):

1. Thumbnailer + right-click "Quick view" + keyboard shortcut — **chosen**: under our control, works on
   GNOME and KDE.
2. Claim Nautilus's previewer D-Bus name — rejected: must handle every file type, breaks with updates.
3. Contribute Markdown to Sushi — slow, not ours to decide; maybe later.

## Structure (so stage 2 isn't blocked)

- **One process per user** (`GtkApplication` with its default unique D-Bus name): a second
  `marky file.md` or `marky --quick file.md` hands the file to the running instance, which opens a
  window. Stage 2's tabs then live in that one process. The process exits when its last window
  closes; it does not stay resident in the background (memory over a few ms of warm start; revisit
  only if the 300 ms target is missed).
- **Code split:** a `marky-core` library (render via the shared JS, path and link resolution, page
  template, file watching) with no GTK widgets, and the GTK app on top. The thumbnailer and quick
  view use the same core.
- **Settings:** stage 1 has none, but reads them from one place stage 2 will write:
  `$XDG_CONFIG_HOME/marky/settings.toml` (works for .deb/.rpm and tarball installs alike; no schema
  to install). Quick view and the thumbnailer read the same file, like the Mac App Group.

## Rendering on Linux (how the shared renderer is used)

- `render.js` already runs without a DOM and returns `{html, headings, title}`; WaveDrom draws to SVG
  strings. On Linux this can run in the WebView's isolated script world (simplest: one engine) or in
  a separate JavaScriptCore context (javascriptcore6 crate, as on Mac). Builder's call after measuring
  start-up; the page shown to the user must not run document JavaScript either way.
- Mermaid needs a DOM. On Linux the visible WebView has one: draw Mermaid diagrams in the isolated
  world of the same WebView (no hidden view), then insert the SVG as the Mac app does (data: image,
  dark-mode invert, source under "Show code"). `render.js`'s `mermaidPending` / `markyMermaidStore`
  flow can be reused. `mermaid.min.js` lives in `Marky/Resources/` (not `Shared/Resources`); read it
  from there, loaded only for documents with a Mermaid block.
- The page template (CSS, theme, width) mirrors `MarkdownRenderer.page(...)` on Mac with the GitHub
  style and the desktop's light/dark; no user settings in stage 1.

## Thumbnailer risk (spike first)

GNOME runs thumbnailers inside bubblewrap with no display and limited file access. Rendering with
WebKitGTK there may not work. Before building the rest, spike: can `marky --thumbnail <in> <out.png>
<size>` produce a PNG in that sandbox (offscreen WebView snapshot)? If not, fall back to a simpler
thumbnail (e.g. the first heading and lines of text drawn with Cairo/Pango) and say so in the README.

## Packaging (stage 1)

- `.deb` and `.rpm` built in Docker (cargo-deb / cargo-generate-rpm), plus a tarball, attached to the
  same GitHub Releases as the Mac DMG (tag names keep working, e.g. a shared version number or a
  `linux-v1.0.0` tag; builder's call — keep `publish-release.sh` and the Mac appcast untouched).
- Packages install: binary, `.desktop` file (MimeType=text/markdown), icon, thumbnailer, Dolphin service
  menu. The Nautilus script + shortcut is installed per user by the app on first run (asked once) or by
  `marky --install-file-manager-integration`.
- Flatpak/Flathub later: its sandbox can't install the thumbnailer or file-manager hooks on the host.

## Testing

- Unit/integration tests for path resolution, link handling and render output in Docker.
- A Docker script that builds, starts the viewer and `--quick` on `Samples/*.md` under a virtual
  display, and saves screenshots (light and dark) — run before every release; also runs the
  thumbnailer on the samples. Compare against the Mac rendering of the same samples.

## Left to the builder

Crate choices beyond gtk4/webkit6, where the renderer runs (isolated world vs. separate JSC context),
embedding vs. installing resources, outline UI form, exact quick-view window size/decoration, tag
naming for Linux releases, Docker image details, and how the README describes Linux (a section in
the existing README).
