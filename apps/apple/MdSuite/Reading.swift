import SwiftUI

extension EnvironmentValues {
    /// Size of the document's text on the Mac, which has no system-wide setting.
    @Entry var textScale = 1.0
    /// Where relative image paths start. Nil when the app cannot read there.
    @Entry var documentFolder: URL?
}

enum TextScale {
    static let key = "textScale"
    static func larger(_ scale: Double) -> Double { min(scale + 0.1, 3) }
    static func smaller(_ scale: Double) -> Double { max(scale - 0.1, 0.5) }
}

enum TextRole {
    case title1, title2, title3, headline, body, code, footnote

    func font(scale: Double) -> Font {
        #if os(macOS)
        // The Mac's own text styles are sized for controls, not for reading.
        let size: Double =
            switch self {
            case .title1: 28
            case .title2: 22
            case .title3: 18
            case .headline, .body: 15
            case .code: 13
            case .footnote: 12.5
            }
        return .system(size: size * scale, design: self == .code ? .monospaced : .default)
        #else
        return switch self {
        case .title1: .title
        case .title2: .title2
        case .title3: .title3
        case .headline: .headline
        case .body: .body
        case .code: .system(.callout, design: .monospaced)
        case .footnote: .footnote
        }
        #endif
    }
}

extension View {
    func readingFont(_ role: TextRole) -> some View { modifier(ReadingFont(role: role)) }
}

private struct ReadingFont: ViewModifier {
    @Environment(\.textScale) private var scale
    let role: TextRole

    func body(content: Content) -> some View { content.font(role.font(scale: scale)) }
}
