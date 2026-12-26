import SwiftUI

/// Colors of a document. The desktop readers keep the same values in
/// crates/mdsuite-desktop/src/theme.rs.
enum Theme {
    static let inlineCode = Color(light: 0xb3256b, dark: 0xf2a2c8)
    static let highlight = Color(light: 0xfff1a3, dark: 0x5c4a00)

    static func heading(_ level: Int) -> Color {
        switch level {
        case 1: Color(light: 0x0550ae, dark: 0x79c0ff)
        case 2: Color(light: 0x0f766e, dark: 0x5eead4)
        default: Color(light: 0x8250df, dark: 0xd2a8ff)
        }
    }

    static func alert(_ alert: Block.Alert) -> Color {
        switch alert {
        case .note: Color(light: 0x0969da, dark: 0x4493f8)
        case .tip: Color(light: 0x1a7f37, dark: 0x3fb950)
        case .important: Color(light: 0x8250df, dark: 0xab7df8)
        case .warning: Color(light: 0x9a6700, dark: 0xd29922)
        case .caution: Color(light: 0xd1242f, dark: 0xf85149)
        }
    }

    static func token(_ kind: Block.Token.Kind) -> Color {
        switch kind {
        case .keyword: Color(light: 0xcf222e, dark: 0xff7b72)
        case .string: Color(light: 0x0a5080, dark: 0xa5d6ff)
        case .comment: Color(light: 0x59636e, dark: 0x9198a1)
        case .number: Color(light: 0x0550ae, dark: 0x79c0ff)
        case .type: Color(light: 0x953800, dark: 0xffa657)
        case .function: Color(light: 0x8250df, dark: 0xd2a8ff)
        case .property: Color(light: 0x116329, dark: 0x7ee787)
        case .added: Color(light: 0x1a7f37, dark: 0x3fb950)
        case .removed: Color(light: 0xd1242f, dark: 0xf85149)
        }
    }
}

extension Color {
    /// Both colors are `0xRRGGBB`; the system picks one as its appearance changes.
    init(light: UInt32, dark: UInt32) {
        #if os(macOS)
        self.init(nsColor: NSColor(name: nil) { appearance in
            let isDark = appearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua
            return NSColor(Color(rgb: isDark ? dark : light))
        })
        #else
        self.init(uiColor: UIColor { traits in
            UIColor(Color(rgb: traits.userInterfaceStyle == .dark ? dark : light))
        })
        #endif
    }

    private init(rgb: UInt32) {
        func part(_ shift: UInt32) -> Double { Double((rgb >> shift) & 0xff) / 255 }
        self.init(red: part(16), green: part(8), blue: part(0))
    }
}
