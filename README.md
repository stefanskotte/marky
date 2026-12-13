# Marky

A small, fast Markdown viewer for macOS, written in Swift, with a Quick Look extension. A Linux version
(GTK 4 + WebKitGTK, same renderer) is in testing, see [Linux](#linux).

| The app (GitHub style, dark): tabs, Files sidebar, images, code | Quick Look (Space in Finder) |
|---|---|
| ![Marky showing a project's README files in three tabs](docs/screenshots/app-tabs.png) | ![Quick Look preview of the same file](docs/screenshots/quicklook.png) |

Markdown is rendered to HTML with [markdown-it](https://github.com/markdown-it/markdown-it) and
[highlight.js](https://highlightjs.org), both running inside JavaScriptCore. The app and the Quick Look
extension use the same renderer, so a file looks the same in both. Pages never run JavaScript of their
own, so a `<script>` in a Markdown file does nothing.

## Install

Download the latest `Marky-<version>.dmg` from [Releases](../../releases), open it and drag Marky to Applications. It is
signed with a Developer ID and notarized by Apple. Requires macOS 14 or later.

From 1.1.0 on, Marky updates itself (Sparkle): it checks daily, or use Marky → Check for Updates…
(turn automatic checks off in Settings → General). 1.0.0 has no updater, so install 1.1.0 by hand once.

Open Marky once so macOS registers the Quick Look extension. On first launch Marky offers to become the
default app for `.md` files (also in Settings).

## Linux

Marky for Linux (in testing) is a viewer plus a quick view, built with GTK 4, libadwaita and WebKitGTK in
Rust. It uses the Mac app's renderer files unchanged (`Shared/Resources`, Mermaid from `Marky/Resources`),
so documents look the same, including WaveDrom and Mermaid diagrams, light and dark.

**Install** from the `linux-v…` [Releases](../../releases) (needs GTK 4.12+, libadwaita 1.4+, WebKitGTK 6.0:
Ubuntu 24.04+, Debian 13+, Fedora 40+, Arch):

- Ubuntu/Debian: `sudo apt install ./marky_<version>-1_amd64.deb`
- Fedora: `sudo dnf install ./marky-<version>-1.x86_64.rpm`
- Others: unpack `marky-<version>-<arch>.tar.gz` and run `./install.sh` (installs to `~/.local`, no root)

**Use:** `marky README.md`, or open `.md` files from the file manager. Back/forward through followed links
(Alt+←/→), outline (Ctrl+Shift+O), find (Ctrl+F), zoom (Ctrl +/−/0), print (Ctrl+P), and reload when the
file changes, keeping the scroll position. One Marky process serves all windows.

**Quick view** (`marky --quick FILE`): a borderless window; Esc or Space closes it, Enter opens a full
window.

- **Files (Nautilus):** Space belongs to Nautilus's own previewer, so Marky adds a script "Quick view
  (Marky)" with **Ctrl+Space**. Marky offers to add it on first start, or run
  `marky --install-file-manager-integration` (restart Files afterwards with `nautilus -q`).
- **Dolphin:** right-click a Markdown file → Quick view (service menu installed by the package).
- **Thumbnails:** file managers that use freedesktop thumbnailers (Nautilus, Nemo, Thunar…) show `.md`
  files as a small page: the first heading and the opening text, drawn as plain text (WebKit can't draw
  without a window, and GNOME runs thumbnailers in a sandbox without a display).

**Build and test** (works on a Mac, in Docker): `linux/dev.sh build | test | shots | shot …`, packages with
`linux/dev.sh package [amd64]` into `linux/dist/`, clean-install checks with
`linux/tests/install-check.sh ubuntu:24.04|fedora:41`, releases with `scripts/publish-linux-release.sh`
(tag `linux-v<version>`, never marked latest, Mac release untouched). Design and plan:
`docs/superpowers/specs/2026-12-12-marky-linux-design.md`, `docs/superpowers/plans/2026-12-12-marky-linux-stage1.md`.

## Features

- GitHub-flavoured Markdown: tables, task lists, strikethrough, autolinks, footnotes, alerts
  (`> [!NOTE]` / TIP / IMPORTANT / WARNING / CAUTION), YAML front matter (folded away), raw HTML
- Syntax highlighting for 36 common languages, with light and dark palettes
- Two styles: **Marky** (its own, follows your font choice) or **GitHub** (exactly as on github.com, via
  [github-markdown-css](https://github.com/sindresorhus/github-markdown-css)); both light and dark
- `:emoji:` shortcodes as on GitHub (`:rocket:` → 🚀)
- [WaveDrom](https://wavedrom.com) diagrams in ` ```wavedrom ` blocks: timing diagrams, register bit fields
  and logic circuits, in light and dark (GitHub itself shows these blocks as code), with the source folded
  away under **Show code**. A block WaveDrom can't read stays code, with the reason above it.
  **Export for GitHub…** (File menu) writes a copy of the file in which each diagram is an SVG image (saved
  in a `wavedrom` folder next to it) with its source under a collapsed **Show code**, so GitHub shows the
  diagrams too
- [Mermaid](https://mermaid.js.org) diagrams in ` ```mermaid ` blocks (flowcharts, sequence, class, state,
  Gantt, pie, ER, mind maps and the rest), drawn as images in light and dark with the source under
  **Show code**. Mermaid (~6 MB) is loaded only when a document has a diagram, in a hidden web view that
  runs nothing from the page; the first diagram of a session takes about half a second. GitHub draws these
  blocks itself, so they need no export. Quick Look draws them too, with the app's copy of Mermaid
- **Quick Look**: press Space on a `.md` file in Finder. It uses the app's appearance, font, size, width and
  highlighting settings
- Reloads automatically when the file changes on disk, keeping your scroll position (works with editors
  that save by replacing the file)
- **Tabs and folders**: a sidebar with **Files** (the project's Markdown files: the git repository, or
  the file's folder) and **Outline** (the headings). Clicking a file or a link shows it in the same tab;
  ⌘-click a link, or right-click a file, to open it in a new tab. Native macOS tabs: ⌘T new tab, ⌘W close,
  ⌃⇥ / ⌃⇧⇥ next/previous tab, ⌘1–⌘8 jump to a tab, ⌘9 last tab, ⌘[ / ⌘] back/forward. ⌘O also opens a folder (it
  shows the folder's README). Open tabs are restored at the next launch. Tabs with the same file name show
  their folder (`hardware › README.md`). In the Files list ↑/↓ move, → opens a folder, ← closes it or goes
  to the parent folder.
- Sidebar ⌃⌘S (hidden by default, slides in; drag its edge to resize), Files ⌃⌘1, Outline ⌃⌘2
- Find with every match highlighted and a match count (⌘F, ⌘G, ⇧⌘G, ⌘E, Esc)
- Zoom (⌘+ / ⌘= / ⌘- / ⌘0), remembered between launches
- Links: web links open in your browser, links to other `.md` files open in Marky, `#anchors` scroll the page
- Relative images next to the file are shown. Paths starting with `/` (`<img src="/Images/board.jpg">`) are read
  from the repository root, as on GitHub
- Print (⌘P), Export as PDF (⌥⌘P, paginated with the print style), Export as HTML (⇧⌘E), Export for GitHub, Reveal in Finder (⇧⌘R), Open in Text Editor (⌥⌘O),
  Copy File Path (⌥⌘C), Reload (⌘R)
- Settings (⌘,): appearance (Auto / Light / Dark), style (Marky / GitHub), font (System / Serif / Rounded / Monospaced), font size,
  line width, syntax highlighting, smart quotes, auto-reload, open files as tabs, show the sidebar in new
  windows (off by default), default app for Markdown files (also asked once on first launch)
- **Every keyboard shortcut is editable** in Settings → Shortcuts (click, press the keys; ⌫ removes,
  right-click resets one, Restore Defaults resets all). Clashes are flagged.

## Build and release

Requires Xcode 16+ and [XcodeGen](https://github.com/yonaskolb/XcodeGen) (`brew install xcodegen`).

```bash
scripts/release.sh --install
```

Builds Release, signs the app and the Quick Look extension with the team's Developer ID
(`Developer ID Application: Stefan Skotte (3WT5WSV6B5)`, hardened runtime, secure timestamp), notarizes and
staples the app, makes `build/release/Marky-<version>.dmg` (signed, notarized, stapled), checks everything
with `codesign` / `spctl`, and with `--install` copies the app to `/Applications`. `--skip-notarize` signs
only. Notarization uses the keychain profile `minibro-notary` (the team's App Store Connect API key, shared
with Minibro); override with `NOTARY_PROFILE=<profile>`. The version is `MARKETING_VERSION` in `project.yml`.

Bundle ids: `dk.enhance-it.marky` and `dk.enhance-it.marky.quicklook` (until 2026-11-26 `app.marky.Marky`;
settings from that are copied over on first launch).

Every build copy registers its own Quick Look extension with macOS. `release.sh` removes its working copies
and runs `scripts/clean-registrations.sh`, which unregisters every Marky except `/Applications/Marky.app`.
Run it yourself after Debug builds from Xcode.

### Publishing a release (with automatic updates)

```bash
scripts/publish-release.sh 1.2.0 notes.md   # version must equal MARKETING_VERSION
```

Run on `main` with a clean tree. It builds and notarizes the DMG (`release.sh`), signs it for Sparkle,
tags `v<version>`, creates the GitHub release, checks the uploaded DMG, and only then adds the release to
`appcast.xml` on `main` (the feed in `SUFeedURL`), so the app never sees an update whose download isn't there.

Updates are signed with an EdDSA key in the login Keychain, account `marky`; its public half is
`SUPublicEDKey` in `project.yml`. **Keep an offline backup** (`generate_keys --account marky -x <file>`,
restore with `-f <file>`): without it installed copies can't take updates. To test updates locally, point
the app at another feed: `defaults write dk.enhance-it.marky MarkyUpdateFeedURL http://localhost:8765/appcast.xml`
(delete the key afterwards).

For a quick Debug build: `xcodegen generate && xcodebuild -project Marky.xcodeproj -scheme Marky -derivedDataPath build build`
(ad-hoc signed).

To make Marky the default app for Markdown: Finder → Get Info on a `.md` file → Open with → Marky →
Change All…

`Samples/Welcome.md` covers every feature and is handy for checking a build.

## Layout

| Path | What |
|------|------|
| `Shared/` | Renderer (`MarkdownRenderer.swift`), JS libraries, `render.js`, `markdown.css`. Built into both targets |
| `Marky/` | The app: AppKit tab windows (`WindowManager`) hosting SwiftUI views, WKWebView, folder scanner, find/zoom bridge (`Resources/bridge.js`), settings |
| `QuickLook/` | Data-based Quick Look preview extension (sandboxed) |
| `linux/core/` | Marky for Linux, no widgets: renders with the shared JS in JavaScriptCore, page template, paths, links, history, settings, file watching, CLI |
| `linux/app/` | Marky for Linux, GTK app: viewer and quick view windows, Mermaid, thumbnailer |
| `linux/data/`, `linux/dev.sh`, `linux/Dockerfile` | Desktop files, icons, service menu, tarball installer; Docker build/test/screenshot harness |
| `scripts/make-icon.swift` | Recreates the app icon |
| `project.yml` | XcodeGen spec (the `.xcodeproj` is generated) |

## Third-party software

Marky bundles [markdown-it](https://github.com/markdown-it/markdown-it),
[markdown-it-footnote](https://github.com/markdown-it/markdown-it-footnote),
[markdown-it-emoji](https://github.com/markdown-it/markdown-it-emoji),
[github-markdown-css](https://github.com/sindresorhus/github-markdown-css),
[WaveDrom](https://github.com/wavedrom/wavedrom) with its parts and [json5](https://github.com/json5/json5) (MIT), and
[highlight.js](https://github.com/highlightjs/highlight.js) (BSD 3-Clause). `github.css` is generated from
github-markdown-css by `scripts/vendor-github-css.py`, and `wavedrom.min.js` by `scripts/vendor-wavedrom.sh`
(loaded only for documents with a `wavedrom` block). Their license texts are in
[`Shared/Resources/THIRD-PARTY-LICENSES.txt`](Shared/Resources/THIRD-PARTY-LICENSES.txt), which is also
shipped inside the app.

The app also bundles [Mermaid](https://github.com/mermaid-js/mermaid) (MIT), whose
single-file build includes d3, dagre, cytoscape, ELK (EPL 2.0), KaTeX, DOMPurify, Chevrotain and others.
`mermaid.min.js` and the license texts of all of them,
[`Marky/Resources/THIRD-PARTY-LICENSES-MERMAID.txt`](Marky/Resources/THIRD-PARTY-LICENSES-MERMAID.txt),
come from `scripts/vendor-mermaid.sh`.

## Known limitations

- Quick Look follows the app's settings only in signed Release builds (they share an App Group); Debug
  builds use the defaults.
- Quick Look has read-only access to the disk (a sandbox exception, allowed outside the App Store) so it
  can show relative images. Remote images may not load there.
- If Space in Finder shows only an icon and file info, Finder may still be holding an old copy of the
  preview (seen after the 2026-11-26 bundle-id change). Log out and in, or restart Finder, to fix it.
- The app isn't sandboxed, so it can read images and linked files next to the document.

## Backlog

- [x] **Signing:** Developer ID + hardened runtime + notarization via `scripts/release.sh`, done 2026-11-26.
- [x] **Quick Look follows the app's settings** via an App Group, done 2026-11-26.
- [x] **Duplicate Quick Look registrations** (3 were listed): `scripts/clean-registrations.sh`, also run by
  `release.sh`. Done 2026-11-26.
- [x] **Smeared name in the Files sidebar / sidebar flashing on load:** SwiftUI's split view laid the sidebar
  out visible and animated it away on load. Replaced with a plain sidebar that starts in the right state and
  slides in when shown (draggable width). Done 2026-11-26.
- [x] **Keyboard in the Files sidebar:** → / ← open and close folders, done 2026-11-26.
- [x] **Same-name tabs** show their folder, done 2026-11-26.
- [x] **Automatic updates** (Sparkle 2, `scripts/publish-release.sh`), done 2026-11-26.
- [x] **Themes and formats:** GitHub style + emoji shortcodes, done 2026-11-26. Other themes, user CSS,
  KaTeX and wiki-links were considered and dropped to keep Marky small (2026-11-26). Mermaid was dropped
  then too, and added on 2026-12-12, loaded only for documents that use it.
- [x] **Folder navigation and tabs:** Files sidebar + native tabs (⌘T / ⌘W), done 2026-11-26.
- [x] **Quick Look relative images**: fixed 2026-11-26 with a read-only sandbox exception.
- [x] **Linux, stage 1** (viewer + quick view + thumbnails), built 2026-12-13, in testing.
- [ ] **Linux, stage 2:** tabs, Files sidebar, settings window, Export for GitHub, and an **auto-updater**
  (requested 2026-12-13; how depends on the install route: package repository, AppImage update info or
  in-app download of the GitHub release).

## License

Marky is released under the [MIT License](LICENSE). The bundled third-party software keeps its own
licenses (see [Third-party software](#third-party-software)).
