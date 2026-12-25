// Make the app given as the first argument open Markdown files.
import AppKit
import UniformTypeIdentifiers

let app = URL(fileURLWithPath: CommandLine.arguments[1])
let markdown = UTType("net.daringfireball.markdown")!
func current() -> URL? { NSWorkspace.shared.urlForApplication(toOpen: markdown) }

print("Before: \(current()?.path ?? "none")")
NSWorkspace.shared.setDefaultApplication(at: app, toOpen: markdown) { error in
    if let error { print("Could not change the default app: \(error.localizedDescription)") }
}
// macOS may ask the person to confirm, so allow time for an answer.
let deadline = Date(timeIntervalSinceNow: 60)
while current()?.standardizedFileURL != app.standardizedFileURL, Date() < deadline {
    RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.2))
}
print("Now: \(current()?.path ?? "none")")
exit(current()?.standardizedFileURL == app.standardizedFileURL ? 0 : 1)
