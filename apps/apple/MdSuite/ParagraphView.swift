import SwiftUI

/// Text, with local images on lines of their own where the app can read them.
struct ParagraphView: View {
    private enum Piece {
        case text([Inline])
        case image(URL, Inline)
    }

    @Environment(\.documentFolder) private var folder
    let content: [Inline]

    var body: some View {
        let pieces = pieces
        VStack(alignment: .leading, spacing: 8) {
            ForEach(pieces.indices, id: \.self) { index in
                switch pieces[index] {
                case .text(let content): Text(attributed(content))
                case .image(let url, let inline): LocalImage(url: url, inline: inline)
                }
            }
        }
    }

    private var pieces: [Piece] {
        guard let folder else { return [.text(content)] }
        var pieces: [Piece] = []
        var text: [Inline] = []
        for inline in content {
            if case .image(let image) = inline, let url = Self.localURL(image.url, in: folder) {
                if !text.isEmpty { pieces.append(.text(text)) }
                text = []
                pieces.append(.image(url, inline))
            } else {
                text.append(inline)
            }
        }
        if !text.isEmpty { pieces.append(.text(text)) }
        return pieces
    }

    /// Nil for remote images, which must not load on their own.
    private static func localURL(_ source: String, in folder: URL) -> URL? {
        guard let url = URL(string: source), url.scheme == nil, url.host() == nil else { return nil }
        let path = url.path(percentEncoded: false)
        return path.isEmpty || path.hasPrefix("//") ? nil : URL(filePath: path, relativeTo: folder)
    }
}

#if os(macOS)
private struct LocalImage: View {
    private nonisolated static let maxBytes = 64 * 1024 * 1024

    let url: URL
    let inline: Inline
    @State private var image: NSImage?

    var body: some View {
        Group {
            if let image {
                SwiftUI.Image(nsImage: image)
                    .resizable()
                    .scaledToFit()
                    .frame(maxWidth: image.size.width, alignment: .leading)
                    .accessibilityLabel(Text(attributed([inline])))
            } else {
                Text(attributed([inline]))
            }
        }
        .task(id: url) { image = await Self.read(url).flatMap(NSImage.init(data:)) }
    }

    @concurrent private nonisolated static func read(_ url: URL) async -> Data? {
        guard let values = try? url.resourceValues(forKeys: [.isRegularFileKey, .fileSizeKey]),
            values.isRegularFile == true, values.fileSize ?? 0 <= maxBytes
        else { return nil }
        return try? Data(contentsOf: url)
    }
}
#else
private struct LocalImage: View {
    let url: URL
    let inline: Inline

    var body: some View { Text(attributed([inline])) }
}
#endif
