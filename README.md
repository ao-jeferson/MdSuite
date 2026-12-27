# MdSuite

**Read and print Markdown with native apps on every system.**

MdSuite is an open source Markdown suite built on a single Rust engine. It has a native reader for macOS, Windows, Linux and Android, and a virtual printer that turns any document into a `.md` file from the print dialog.

Leia em português: [README.pt-BR.md](README.pt-BR.md).

| Part | Folder | Status |
|---|---|---|
| Engine | [`crates/mdsuite-engine`](crates/mdsuite-engine) | Used by the reader and the printer |
| Reader for Mac, iPhone and iPad | [`apps/apple`](apps/apple) | SwiftUI |
| Reader for Linux | [`apps/linux`](apps/linux) | GTK 4 and libadwaita |
| Reader for Windows | [`apps/windows`](apps/windows) | WinUI 3 |
| Reader for Android | [`apps/android`](apps/android) | Jetpack Compose |
| `.md` printer | [`printer`](printer/README.md) | Prototypes for macOS, Windows, Linux and Android |

See the [architecture](docs/architecture.md) and [how to publish a release](docs/releases.md). The first desktop reader, built with egui, remains in [`apps/reader`](apps/reader).

## Getting started

Each platform has its own build steps. The Portuguese README has the full commands for each one:

- Linux: `cargo run --release -p mdsuite-linux -- file.md`
- Windows: `dotnet publish apps/windows/MdSuite.csproj -c Release -r win-x64 -p:Platform=x64`
- Mac: `apps/apple/macos/install.sh --default`
- Android: see [`.github/workflows/android.yml`](.github/workflows/android.yml)

## What the readers do

- Open a file or a whole folder, from the buttons, from the keyboard, by drag and drop or from the command line.
- Show tables, task lists, footnotes, syntax-highlighted code and local images.
- Reload the file when another program changes it.
- Do not access the network. Remote images appear as links, and links never launch programs.

## Tests

```sh
cargo test -p mdsuite-engine -p mdsuite-ffi -p mdsuite-reader -p printer-core -p mdvp-ipp-adapter
```

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request. Report security problems privately, as described in [SECURITY.md](SECURITY.md). This project follows the [Code of Conduct](CODE_OF_CONDUCT.md).

## License

The code is under the [MIT license](LICENSE). The Source Sans 3 font, included in the reader, is under the [OFL 1.1](apps/reader/assets/SourceSans3-OFL.txt).
