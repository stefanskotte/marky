import Foundation
import JavaScriptCore

/// Renders Markdown to HTML with markdown-it + highlight.js running in
/// JavaScriptCore. Used by both the app and the Quick Look extension, so the
/// output is identical in both and needs no JavaScript in the page itself.
final class MarkdownRenderer {
    struct Heading: Identifiable, Hashable, Decodable {
        let level: Int
        let text: String
        let id: String
    }

    struct Output: Decodable {
        let html: String
        let headings: [Heading]
        let title: String?
        /// ```mermaid sources that have no drawing yet (see `storeMermaid`); shown as code for now.
        var mermaidPending: [String]? = nil
    }

    struct Options {
        var highlightCode = true
        var smartTypography = true
    }

    private let context: JSContext
    private let renderFunction: JSValue

    private static var bundle: Bundle { Bundle(for: MarkdownRenderer.self) }

    init?() {
        guard let context = JSContext() else { return nil }
        var failed = false
        context.exceptionHandler = { _, exception in
            NSLog("Marky renderer JS error: \(exception?.toString() ?? "?")")
            failed = true
        }
        for name in ["markdown-it.min", "markdown-it-footnote.min", "markdown-it-emoji.min", "highlight.min", "render"] {
            guard let url = Self.bundle.url(forResource: name, withExtension: "js"),
                  let source = try? String(contentsOf: url, encoding: .utf8) else {
                NSLog("Marky: missing resource \(name).js")
                return nil
            }
            context.evaluateScript(source, withSourceURL: url)
        }
        guard !failed, let fn = context.objectForKeyedSubscript("markyRender"), !fn.isUndefined else {
            return nil
        }
        self.context = context
        self.renderFunction = fn
    }

    private var waveDromLoaded = false

    /// WaveDrom (~130 KB) is evaluated only once a document has a ```wavedrom block, so other
    /// documents and the first render pay nothing for it.
    private func loadWaveDromIfNeeded(for markdown: String) {
        guard !waveDromLoaded, markdown.range(of: "wavedrom", options: .caseInsensitive) != nil else { return }
        waveDromLoaded = true
        guard let url = Self.bundle.url(forResource: "wavedrom.min", withExtension: "js"),
              let source = try? String(contentsOf: url, encoding: .utf8) else {
            NSLog("Marky: missing resource wavedrom.min.js")
            return
        }
        context.evaluateScript(source, withSourceURL: url)
    }

    func render(_ markdown: String, options: Options = Options()) -> Output {
        loadWaveDromIfNeeded(for: markdown)
        let opts: [String: Any] = ["highlight": options.highlightCode, "typographer": options.smartTypography]
        guard let json = renderFunction.call(withArguments: [markdown, opts])?.toString(),
              let data = json.data(using: .utf8),
              let output = try? JSONDecoder().decode(Output.self, from: data) else {
            let escaped = markdown
                .replacingOccurrences(of: "&", with: "&amp;")
                .replacingOccurrences(of: "<", with: "&lt;")
            return Output(html: "<pre>\(escaped)</pre>", headings: [], title: nil)
        }
        return output
    }

    struct WaveDromBlock: Decodable {
        /// Source lines of the fenced block, 0-based, end exclusive.
        let start: Int
        let end: Int
        let svg: String?
        let error: String?
    }

    /// The ```wavedrom blocks of a document, drawn as standalone SVG files (for Export for GitHub).
    func waveDromBlocks(_ markdown: String) -> [WaveDromBlock] {
        loadWaveDromIfNeeded(for: markdown)
        guard let fn = context.objectForKeyedSubscript("markyWaveDromBlocks"), !fn.isUndefined,
              let json = fn.call(withArguments: [markdown])?.toString(),
              let blocks = try? JSONDecoder().decode([WaveDromBlock].self, from: Data(json.utf8)) else { return [] }
        return blocks
    }

    static func waveDromBlocksShared(_ markdown: String) -> [WaveDromBlock] {
        sharedLock.lock()
        defer { sharedLock.unlock() }
        if !sharedMade {
            sharedInstance = MarkdownRenderer()
            sharedMade = true
        }
        return sharedInstance?.waveDromBlocks(markdown) ?? []
    }

    /// Hands drawn Mermaid diagrams (source → svg, width, height, or error) to the shared
    /// renderer, which shows them in place of those blocks from the next render on.
    static func storeMermaid(_ results: [String: [String: String]]) {
        guard !results.isEmpty else { return }
        sharedLock.lock()
        defer { sharedLock.unlock() }
        guard let context = sharedInstance?.context,
              let fn = context.objectForKeyedSubscript("markyMermaidStore"), !fn.isUndefined else { return }
        fn.call(withArguments: [results])
    }

    // MARK: - Shared instance

    private static let sharedLock = NSLock()
    private static var sharedInstance: MarkdownRenderer?
    private static var sharedMade = false

    /// Builds the shared renderer (~25 ms of loading scripts into JavaScriptCore) on a background
    /// thread, so it is ready by the time the first document needs it.
    static func warmUp(options: Options = Options()) {
        DispatchQueue.global(qos: .userInitiated).async {
            _ = renderShared("# Marky\n", options: options)
        }
    }

    /// Renders with one long-lived renderer per process (the app, or the Quick Look extension,
    /// which handles many previews). Calls are serialised; a call made while warmUp is still
    /// building the renderer waits for it rather than building a second one.
    static func renderShared(_ markdown: String, options: Options = Options()) -> Output? {
        sharedLock.lock()
        defer { sharedLock.unlock() }
        if !sharedMade {
            sharedInstance = MarkdownRenderer()
            sharedMade = true
        }
        return sharedInstance?.render(markdown, options: options)
    }

    // MARK: - Page assembly

    static let stylesheet = resource("markdown", "css")
    /// github-markdown-css, applied when the article has class markdown-body (the GitHub style).
    static let githubStylesheet = resource("github", "css")

    private static func resource(_ name: String, _ ext: String) -> String {
        guard let url = bundle.url(forResource: name, withExtension: ext),
              let text = try? String(contentsOf: url, encoding: .utf8) else { return "" }
        return text
    }

    /// Page-level JavaScript is never allowed: raw HTML in a Markdown file must
    /// not be able to run scripts.
    static let contentSecurityPolicy =
        "default-src 'none'; img-src * data: blob: marky-doc: cid:; media-src * marky-doc:; " +
        "style-src 'unsafe-inline'; font-src data: marky-doc:; script-src 'none'"

    static func page(body: String, title: String, style: PageStyle, theme: String? = nil) -> String {
        """
        <!doctype html>
        <html\(theme.map { " data-theme=\"\($0)\"" } ?? "")\(style.look == .github ? " class=\"gh\"" : "")>
        <head>
        <meta charset="utf-8">
        <meta http-equiv="Content-Security-Policy" content="\(contentSecurityPolicy)">
        <meta name="viewport" content="width=device-width, initial-scale=1">
        <title>\(escape(title))</title>
        <style>\(stylesheet)</style>
        <style>\(githubStylesheet)</style>
        <style id="marky-vars">\(style.css)</style>
        </head>
        <body>
        <article id="content"\(style.look == .github ? " class=\"markdown-body\"" : "")>
        \(body)
        </article>
        </body>
        </html>
        """
    }

    static func escape(_ s: String) -> String {
        s.replacingOccurrences(of: "&", with: "&amp;")
            .replacingOccurrences(of: "<", with: "&lt;")
            .replacingOccurrences(of: ">", with: "&gt;")
            .replacingOccurrences(of: "\"", with: "&quot;")
    }
}

/// The user-adjustable look, expressed as CSS variables plus the style class.
struct PageStyle: Equatable {
    /// Marky's own stylesheet, or github.com's (which keeps GitHub's font).
    enum Look: String, CaseIterable, Identifiable {
        case marky, github
        var id: String { rawValue }
        var label: String { self == .marky ? "Marky" : "GitHub" }
    }

    enum Font: String, CaseIterable, Identifiable {
        case system, serif, rounded, mono
        var id: String { rawValue }
        var label: String {
            switch self {
            case .system: "System"
            case .serif: "Serif"
            case .rounded: "Rounded"
            case .mono: "Monospaced"
            }
        }
        var css: String {
            switch self {
            case .system: "-apple-system, BlinkMacSystemFont, \"Helvetica Neue\", sans-serif"
            case .serif: "ui-serif, \"New York\", Charter, Georgia, serif"
            case .rounded: "ui-rounded, \"SF Pro Rounded\", -apple-system, sans-serif"
            case .mono: "ui-monospace, \"SF Mono\", Menlo, monospace"
            }
        }
    }

    enum Width: String, CaseIterable, Identifiable {
        case narrow, medium, wide, full
        var id: String { rawValue }
        var label: String { rawValue.capitalized }
        var css: String {
            switch self {
            case .narrow: "680px"
            case .medium: "860px"
            case .wide: "1100px"
            case .full: "none"
            }
        }
    }

    var look: Look = .marky
    var font: Font = .system
    var fontSize: Double = 16
    var width: Width = .medium

    var css: String {
        ":root{--marky-font:\(font.css);--marky-size:\(Int(fontSize))px;--marky-width:\(width.css);}"
    }
}
