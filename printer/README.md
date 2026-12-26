# Markdown Virtual Printer

**Print to Markdown from the native print dialog.**

An open source virtual printer designed to appear alongside physical printers in the operating system print dialog. Applications submit print jobs through the native system pipeline; the printer prepares a Markdown document and opens the system save dialog.

Development priority: macOS, Windows, then Linux. An experimental native Android print-service prototype now builds in CI and still needs device validation; iOS remains on the roadmap without a target date.

The shared Rust core reads the document delivered by the print system and generates Markdown. The **Keep formatting** checkbox is enabled by default and structures readable text as a report; when unchecked, extracted text is kept as Markdown source. The macOS/Linux IPP prototype currently represents this choice with two printer destinations; its custom print-dialog checkbox remains to be solved. Print pipelines may flatten document semantics, so exact visual fidelity cannot always be reconstructed from a print job.

## Architecture

- Shared Rust core: reads text and PDF print jobs and generates Markdown.
- Native OS adapter: registers and handles the virtual printer through the system print pipeline.
- Native UI: presents the platform save dialog and formatting option.

## Development status

The Rust core is shared across platform adapters. A loopback-only Rust IPP adapter prototype is being developed for macOS and Linux; the released CUPS backend packages remain experimental and have not yet been replaced. See [ROADMAP.md](ROADMAP.md) and [the adapter notes](crates/ipp-adapter/README.md) for platform status.

## Community

Contributions are welcome through pull requests. See [CONTRIBUTING.md](CONTRIBUTING.md), [ROADMAP.md](ROADMAP.md), and [docs/BRANCHING.md](docs/BRANCHING.md).

[Português (Brasil)](README.pt-BR.md) · [Architecture](docs/architecture.md) · [Release process](docs/releases.md)

Platform prototypes: [macOS/Linux IPP adapter](crates/ipp-adapter/README.md) · [Windows](platforms/windows/README.md) · [Android](platforms/android/README.md).

MIT License. See [LICENSE](LICENSE).
