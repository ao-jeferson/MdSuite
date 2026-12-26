import Foundation

/// The document tree built by the Rust engine. Mirrors
/// crates/mdsuite-engine/src/document.rs.
struct Document: Decodable, Sendable {
    let blocks: [Block]

    static func parse(_ data: Data) throws -> Document {
        let json = data.withUnsafeBytes { bytes in
            mdsuite_parse(bytes.bindMemory(to: UInt8.self).baseAddress, bytes.count)
        }
        guard let json else { throw CocoaError(.fileReadCorruptFile) }
        defer { mdsuite_free(json) }
        return try JSONDecoder().decode(Document.self, from: Data(bytes: json, count: strlen(json)))
    }

    /// Headings in reading order, with the top-level block that holds each.
    var outline: [(heading: Heading, block: Int)] {
        blocks.enumerated().flatMap { index, block in
            block.headings.map { ($0, index) }
        }
    }
}

indirect enum Block: Decodable, Sendable {
    case heading(Heading)
    case paragraph([Inline])
    case code(Code)
    case quote(Quote)
    case list(List)
    case table(Table)
    case footnote(Footnote)
    case html([Token])
    case rule

    struct Code: Decodable, Sendable {
        let lang: String
        let tokens: [Token]
    }

    /// A stretch of code that has one color.
    struct Token: Decodable, Sendable {
        enum Kind: String, Decodable, Sendable {
            case keyword, string, comment, number, type, function, property, added, removed
        }

        let kind: Kind?
        let text: String
    }

    struct Quote: Decodable, Sendable {
        let alert: Alert?
        let blocks: [Block]
    }

    enum Alert: String, Decodable, Sendable {
        case note, tip, important, warning, caution
    }

    struct List: Decodable, Sendable {
        let start: UInt64?
        let items: [Item]
    }

    struct Item: Decodable, Sendable {
        let checked: Bool?
        let blocks: [Block]
    }

    struct Table: Decodable, Sendable {
        let align: [Align]
        let header: [[Inline]]
        let rows: [[[Inline]]]
    }

    struct Footnote: Decodable, Sendable {
        let label: String
        let blocks: [Block]
    }

    enum Align: String, Decodable, Sendable {
        case left, center, right
    }

    private enum Kind: String, Decodable {
        case heading, paragraph, code, quote, list, table, footnote, html, rule
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: TaggedKeys.self)
        func value<T: Decodable>() throws -> T { try container.decode(T.self, forKey: .value) }
        switch try container.decode(Kind.self, forKey: .type) {
        case .heading: self = .heading(try value())
        case .paragraph: self = .paragraph(try value())
        case .code: self = .code(try value())
        case .quote: self = .quote(try value())
        case .list: self = .list(try value())
        case .table: self = .table(try value())
        case .footnote: self = .footnote(try value())
        case .html: self = .html(try value())
        case .rule: self = .rule
        }
    }

    var headings: [Heading] {
        switch self {
        case .heading(let heading): [heading]
        case .quote(let quote): quote.blocks.flatMap(\.headings)
        case .footnote(let footnote): footnote.blocks.flatMap(\.headings)
        case .list(let list): list.items.flatMap { $0.blocks.flatMap(\.headings) }
        default: []
        }
    }
}

struct Heading: Decodable, Sendable {
    let level: Int
    let id: String
    let content: [Inline]

    var text: String {
        content.map { inline in
            switch inline {
            case .text(let run): run.text
            case .image(let image): image.alt
            case .lineBreak: " "
            }
        }.joined()
    }
}

enum Inline: Decodable, Sendable {
    case text(Run)
    case image(Image)
    case lineBreak

    struct Run: Decodable, Sendable {
        let text: String
        let style: Style
        let link: String?
    }

    struct Image: Decodable, Sendable {
        let url: String
        let alt: String
    }

    struct Style: Decodable, Sendable {
        let strong: Bool
        let emphasis: Bool
        let strikethrough: Bool
        let code: Bool
        let highlight: Bool
        let color: TextColor?
    }

    /// `0xRRGGBB`, one for each appearance.
    struct TextColor: Decodable, Sendable {
        let light: UInt32
        let dark: UInt32
    }

    private enum Kind: String, Decodable {
        case text, image, lineBreak
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: TaggedKeys.self)
        switch try container.decode(Kind.self, forKey: .type) {
        case .text: self = .text(try container.decode(Run.self, forKey: .value))
        case .image: self = .image(try container.decode(Image.self, forKey: .value))
        case .lineBreak: self = .lineBreak
        }
    }
}

private enum TaggedKeys: String, CodingKey {
    case type, value
}
