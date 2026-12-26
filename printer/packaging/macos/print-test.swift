// Print a sample through the same AppKit path that apps use, without the dialog.
// Usage: print-test.swift <printer display name> <job title>
import AppKit

let arguments = CommandLine.arguments
_ = NSApplication.shared
let text = NSTextView(frame: NSRect(x: 0, y: 0, width: 450, height: 600))
text.string = "Relatório de teste\n\nTexto impresso por um aplicativo: ação, coração.\n\n- Primeiro\n- Segundo\n"
let info = NSPrintInfo()
guard let printer = NSPrinter(name: arguments[1]) else {
    print("Printer not found. Available: \(NSPrinter.printerNames)")
    exit(1)
}
info.printer = printer
let operation = NSPrintOperation(view: text, printInfo: info)
operation.jobTitle = arguments[2]
operation.showsPrintPanel = false
operation.showsProgressPanel = false
print("Sent: \(operation.run())")
