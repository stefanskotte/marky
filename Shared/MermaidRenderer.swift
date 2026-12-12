import AppKit
import WebKit

/// Draws ```mermaid blocks. Mermaid lays out text, so it needs a real browser engine rather than
/// the JavaScriptCore renderer: it runs in a hidden web view, made only when a document has a
/// diagram and closed again after a while without one. The page in that view runs no script of
/// its own and may load nothing; Mermaid runs in the app's own script world.
///
/// Each diagram comes back as a standalone SVG, which is handed to the Markdown renderer
/// (`MarkdownRenderer.storeMermaid`) and shown as an image, like WaveDrom's.
@MainActor
final class MermaidRenderer: NSObject, WKNavigationDelegate {
    static let shared = MermaidRenderer()

    private var webView: WKWebView?
    private var loading: Task<Bool, Never>?
    private var pageLoaded: CheckedContinuation<Void, Never>?
    private var counter = 0
    private var idleGeneration = 0
    /// Diagrams being drawn, so two tabs asking for the same one share the work.
    private var inFlight: [String: Task<[String: String], Never>] = [:]

    /// Seconds without a diagram before the hidden web view (and its ~6 MB of script) is dropped.
    private static let idleTimeout: UInt64 = 120

    /// The app's copy; the Quick Look extension reads it from the app it is inside
    /// (Marky.app/Contents/PlugIns/MarkyQuickLook.appex), so the bundle holds it once.
    private static let mermaidSource: String? = {
        let containingApp = Bundle.main.bundleURL.deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("Resources/mermaid.min.js")
        guard let url = Bundle.main.url(forResource: "mermaid.min", withExtension: "js")
                ?? (FileManager.default.isReadableFile(atPath: containingApp.path) ? containingApp : nil)
        else { return nil }
        return try? String(contentsOf: url, encoding: .utf8)
    }()

    private static let page = """
        <!doctype html><html><head><meta charset="utf-8">
        <meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">
        </head><body></body></html>
        """

    /// Draws each source and stores the results with the Markdown renderer. Afterwards a render of
    /// the document shows them.
    func draw(_ sources: [String]) async {
        var results: [String: [String: String]] = [:]
        var mine: [String: Task<[String: String], Never>] = [:]
        for source in Set(sources) {
            if let task = inFlight[source] { mine[source] = task; continue }
            let task = Task { await self.drawOne(source) }
            inFlight[source] = task
            mine[source] = task
        }
        for (source, task) in mine {
            results[source] = await task.value
            inFlight[source] = nil
        }
        MarkdownRenderer.storeMermaid(results)
        scheduleIdleTeardown()
    }

    /// `draw`, but stops waiting after `seconds` (the diagrams then stay as code; the drawing goes
    /// on and is kept for next time). For Quick Look, which must answer in time.
    nonisolated func draw(_ sources: [String], within seconds: Double) async {
        let once = ResumeOnce()
        await withCheckedContinuation { (continuation: CheckedContinuation<Void, Never>) in
            once.set(continuation)
            Task { @MainActor in await self.draw(sources); once.resume() }
            Task { try? await Task.sleep(nanoseconds: UInt64(seconds * 1_000_000_000)); once.resume() }
        }
    }

    private func drawOne(_ source: String) async -> [String: String] {
        guard await load(), let webView else { return ["error": "Mermaid could not be loaded."] }
        counter += 1
        do {
            let value = try await webView.callAsyncJavaScript(
                "return await markyMermaid(source, id)",
                arguments: ["source": source, "id": "marky-mermaid-\(counter)"],
                contentWorld: .defaultClient)
            guard let dict = value as? [String: Any] else { return ["error": "Mermaid returned nothing."] }
            return dict.compactMapValues { ($0 as? String) ?? ($0 as? NSNumber)?.stringValue }
        } catch {
            let message = (error as NSError).userInfo["WKJavaScriptExceptionMessage"] as? String
            return ["error": message ?? error.localizedDescription]
        }
    }

    // MARK: Hidden web view

    private func load() async -> Bool {
        if let loading { return await loading.value }
        let task = Task { await self.makeWebView() }
        loading = task
        let ok = await task.value
        if !ok { loading = nil; webView = nil }
        return ok
    }

    private func makeWebView() async -> Bool {
        guard let source = Self.mermaidSource else {
            NSLog("Marky: missing resource mermaid.min.js")
            return false
        }
        let config = WKWebViewConfiguration()
        config.defaultWebpagePreferences.allowsContentJavaScript = false
        config.websiteDataStore = .nonPersistent()
        // Mermaid measures text as it lays out, so the view needs a size, though it is never shown. Wide
        // diagrams (Gantt charts) fill this width: the page's medium width, so their text stays readable.
        let webView = WKWebView(frame: NSRect(x: 0, y: 0, width: 860, height: 900), configuration: config)
        webView.navigationDelegate = self
        self.webView = webView
        await withCheckedContinuation { continuation in
            pageLoaded = continuation
            webView.loadHTMLString(Self.page, baseURL: nil)
        }
        do {
            // Evaluated as a script (not a function body) so the bundle can define its globals.
            _ = try await webView.evaluateJavaScript(source + "\n;" + Self.helper + "\ntrue;", in: nil, contentWorld: .defaultClient)
            return true
        } catch {
            NSLog("Marky: Mermaid failed to load: \(error)")
            return false
        }
    }

    /// Draws one diagram and turns it into a standalone image: its natural size as width and
    /// height (Mermaid's own is "100%"), and the error element Mermaid leaves behind removed.
    private static let helper = """
        mermaid.initialize({ startOnLoad: false, securityLevel: "strict", theme: "default",
                             htmlLabels: false, flowchart: { htmlLabels: false } });
        globalThis.markyMermaid = async function (source, id) {
          try {
            var svg = (await mermaid.render(id, source)).svg;
            var doc = new DOMParser().parseFromString(svg, "image/svg+xml");
            var root = doc.documentElement;
            var box = (root.getAttribute("viewBox") || "").trim().split(/[\\s,]+/).map(Number);
            var width = box.length === 4 && box[2] > 0 ? box[2] : parseFloat(root.getAttribute("width")) || 600;
            var height = box.length === 4 && box[3] > 0 ? box[3] : parseFloat(root.getAttribute("height")) || 400;
            width = Math.ceil(width); height = Math.ceil(height);
            root.setAttribute("width", width);
            root.setAttribute("height", height);
            root.style.removeProperty("max-width");
            return { svg: new XMLSerializer().serializeToString(root), width: width, height: height };
          } catch (e) {
            return { error: String(e && e.message || e).trim() };
          } finally {
            ["d" + id, id].forEach(function (x) { var el = document.getElementById(x); if (el) el.remove(); });
          }
        };
        """

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        pageLoaded?.resume()
        pageLoaded = nil
    }

    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: any Error) {
        pageLoaded?.resume()
        pageLoaded = nil
    }

    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
                 decisionHandler: @escaping @MainActor (WKNavigationActionPolicy) -> Void) {
        // Only the blank page above; Mermaid output never navigates anywhere.
        decisionHandler(action.request.url?.absoluteString == "about:blank" ? .allow : .cancel)
    }

    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        pageLoaded?.resume()
        pageLoaded = nil
        self.webView = nil
        loading = nil
    }

    private func scheduleIdleTeardown() {
        idleGeneration += 1
        let generation = idleGeneration
        Task {
            try? await Task.sleep(nanoseconds: Self.idleTimeout * 1_000_000_000)
            guard generation == self.idleGeneration, self.inFlight.isEmpty else { return }
            self.webView = nil
            self.loading = nil
        }
    }
}

/// Resumes a continuation at most once, whichever of two tasks gets there first.
private final class ResumeOnce: @unchecked Sendable {
    private let lock = NSLock()
    private var continuation: CheckedContinuation<Void, Never>?

    func set(_ continuation: CheckedContinuation<Void, Never>) {
        lock.lock(); self.continuation = continuation; lock.unlock()
    }

    func resume() {
        lock.lock(); let c = continuation; continuation = nil; lock.unlock()
        c?.resume()
    }
}
