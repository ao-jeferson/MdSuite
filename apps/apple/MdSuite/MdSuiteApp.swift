import SwiftUI

@main
struct MdSuiteApp: App {
    @State private var reader = Reader()
    @AppStorage(TextScale.key) private var textScale = 1.0

    var body: some Scene {
        #if os(macOS)
        Window("MdSuite", id: "reader") {
            MacReaderView(reader: reader)
                .frame(minWidth: 480, minHeight: 320)
        }
        .defaultSize(width: 1100, height: 780)
        .commands {
            CommandGroup(replacing: .newItem) {
                Button("Open File…") { reader.pick(folder: false) }
                    .keyboardShortcut("o")
                Button("Open Folder…") { reader.pick(folder: true) }
                    .keyboardShortcut("o", modifiers: [.command, .shift])
            }
            CommandGroup(before: .toolbar) {
                Button("Zoom In") { textScale = TextScale.larger(textScale) }
                    .keyboardShortcut("+")
                Button("Zoom Out") { textScale = TextScale.smaller(textScale) }
                    .keyboardShortcut("-")
                Button("Actual Size") { textScale = 1 }
                    .keyboardShortcut("0")
                Divider()
            }
            SidebarCommands()
            InspectorCommands()
        }
        #else
        WindowGroup { ReaderView() }
        #endif
    }
}
