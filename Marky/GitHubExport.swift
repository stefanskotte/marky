import Foundation

/// "Export for GitHub": GitHub shows ```wavedrom blocks as code, so the exported copy has each one
/// replaced by an SVG image saved in a `wavedrom` folder next to it. Everything else is unchanged.
enum GitHubExport {
    struct Result {
        var markdown: String
        /// File name in the `wavedrom` folder → SVG.
        var images: [(name: String, svg: String)]
        /// Blocks WaveDrom couldn't read; they are left as code.
        var failed: [String]
    }

    static let imageFolder = "wavedrom"

    /// `baseName` names the images (`<baseName>-1.svg`, …), normally the exported file's name.
    static func convert(_ markdown: String, baseName: String) -> Result {
        let blocks = MarkdownRenderer.waveDromBlocksShared(markdown)
        var lines = markdown.components(separatedBy: "\n")
        var images: [(String, String)] = []
        var failed: [String] = []
        // Back to front, so earlier line numbers stay valid while lines are replaced.
        for block in blocks.reversed() {
            guard block.start >= 0, block.end <= lines.count, block.start < block.end else { continue }
            guard let svg = block.svg else {
                failed.append("line \(block.start + 1): \(block.error ?? "unknown error")")
                continue
            }
            let number = blocks.filter { $0.svg != nil && $0.start <= block.start }.count
            let name = "\(baseName)-\(number).svg"
            let path = (imageFolder + "/" + name).addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) ?? name
            // Keep a list item's indentation or a quote's "> " in front of the image.
            let prefixChars: Set<Character> = [" ", "\t", ">"]
            let prefix = String(lines[block.start].prefix(while: { prefixChars.contains($0) }))
            lines.replaceSubrange(block.start..<block.end, with: [prefix + "![WaveDrom diagram \(number)](\(path))"])
            images.append((name, svg))
        }
        return Result(markdown: lines.joined(separator: "\n"), images: images.reversed(), failed: failed.reversed())
    }

    /// Writes the converted Markdown to `url` and its images to `wavedrom/` beside it.
    static func write(_ markdown: String, to url: URL) throws -> Result {
        let result = convert(markdown, baseName: url.deletingPathExtension().lastPathComponent)
        if !result.images.isEmpty {
            let folder = url.deletingLastPathComponent().appendingPathComponent(imageFolder, isDirectory: true)
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            for image in result.images {
                try image.svg.write(to: folder.appendingPathComponent(image.name), atomically: true, encoding: .utf8)
            }
        }
        try result.markdown.write(to: url, atomically: true, encoding: .utf8)
        return result
    }
}
