// Make the app given as the first argument open Markdown files.
import AppKit
import UniformTypeIdentifiers

let app = URL(fileURLWithPath: CommandLine.arguments[1])
let markdown = UTType("net.daringfireball.markdown")!
if let previous = NSWorkspace.shared.urlForApplication(toOpen: markdown) {
    print("Before: \(previous.path)")
}
try await NSWorkspace.shared.setDefaultApplication(at: app, toOpen: markdown)
print("Now: \(NSWorkspace.shared.urlForApplication(toOpen: markdown)?.path ?? "none")")
