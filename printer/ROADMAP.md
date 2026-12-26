# Roadmap

GitHub Issues and the public project board track individual work items.

## In progress

- Shared Rust core: text and PDF input, two Markdown output modes, native adapter C ABI.
- macOS: the Rust loopback-only IPP adapter compiles, but the release package still installs the old CUPS backend that cannot write its protected SIP path. Replace its installer/lifecycle with the user-session IPP app before distributing it; then validate queue registration and save flow.
- Windows: the Print Support Virtual Printer uses the native Windows print API. CI creates a Store-submission MSIX for version tags; a Microsoft Partner Center app reservation and publisher identity are required, then Store certification/re-signing and Windows 11 24H2 host validation remain.
- Linux: the Rust loopback-only IPP adapter compiles, but releases still install a system CUPS backend/PPD package. Replace packaging with the IPP user-session service and validate queue registration/save flow; add a GPG-signed repository or release signature before distribution.
- Android: native PrintService app and CI APK build are implemented for ARM64 and x86_64; installation and print-job flow still need device validation.

## Planned

- Package and validate the macOS loopback IPP integration without writing to SIP-protected CUPS directories; sign and notarize with Developer ID.
- Sign the Windows Print Support virtual printer MSIX with a trusted code-signing identity and validate installation/printing on Windows 11 24H2+.
- Package and validate Linux user-session IPP integration without installing a custom CUPS backend or PPD; add release signing.
- Preserve document structure where the OS print job provides it.
- Evaluate OCR for image-based and scanned print jobs.
- Add report formatting options for chat output.
- Validate Android print-service registration, notification-to-save flow, and Rust JNI conversion on a device; configure a production release keystore instead of debug signing.

## Later

- iOS support, without a target date.
