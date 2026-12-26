# Architecture

The product is a virtual printer exposed by each operating system. Its native adapter receives a spooled print job, calls the shared Rust core, and asks the user where to save the `.md` file.

```text
Application -> native print queue -> OS adapter -> Rust core -> native Save dialog -> .md
```

## Shared core

The core currently accepts UTF-8 plain text, Markdown, and PDF. PDF reading is local and bounded to 256 MiB. The core interprets the page (glyphs, lines, boxes, pictures) and rebuilds headings, lists, tables, code, quotes, columns, cards, links, colors, and reading order from their position. Pictures are saved in a `<name>-images` folder beside the document. macOS writes wrong characters for joined letters, alternate digits, and icons, so those are recognized by comparing their drawings; symbols that match no letter are left out. The core itself does not write files or make network requests. Its C ABI is intended for platform front ends.

The native **Keep formatting** checkbox is enabled by default. Checked, the core organizes headings, lists, quotes, and paragraphs; unchecked, it retains extracted text without report formatting. The print pipeline may flatten styling or structure before the core receives the job; the core cannot recreate information that is no longer present. Scanned PDFs require OCR, which remains on the roadmap.

## Native adapters

- macOS and Linux: an initial Rust IPP adapter prototype binds to loopback, accepts the core's PDF/text formats, and hands jobs to a user-session helper that invokes the native save dialog. Two destinations represent formatted report and Markdown-source output. The dialog-to-file flow, queue registration, and native print-dialog behavior remain unvalidated. It must not install a CUPS backend into system directories, use a kernel extension, or require disabling SIP; current released packages still contain the old experimental CUPS backend.
- Windows: the supported direction is a Print Support virtual printer packaged as MSIX; its workflow must call the Rust core and use the OS save destination.
- Android: a native `PrintService` receives the system-spooled PDF. The user chooses the `.md` destination through Android's Storage Access Framework after tapping a notification; Rust conversion runs in-process through JNI.

The Android APK now builds in CI for ARM64 and x86_64, but it has not yet been validated on a physical device. Windows requires Windows 11 24H2 (build 26100) or later according to its package manifest and still needs host validation. The IPP prototype is not yet certified as IPP Everywhere; it accepts only the formats currently handled by the Rust core. The repository is still validating desktop print registration and save flows; current installers are experimental.

## Privacy

Jobs are processed locally. Never execute extracted content. Adapters must validate formats and sizes and must not log document contents.
