# macOS

Install the printer from a repository checkout, as the logged-in user and without `sudo`:

```sh
printer/packaging/macos/install.sh            # add "Markdown Virtual Printer"
printer/packaging/macos/install.sh --default  # and make it the default printer
printer/packaging/macos/uninstall.sh          # remove everything
```

It copies the [IPP adapter](../../crates/ipp-adapter/README.md) and its save-dialog agent to `~/Library/Application Support/MdSuite/Printer`, starts them at login with a LaunchAgent, and adds a CUPS queue that points to `127.0.0.1:8631`. Nothing is written to paths protected by System Integrity Protection. The log is `~/Library/Logs/MdSuite-Printer.log`.

CI installs the printer on macOS, prints through AppKit, and checks the Markdown file. Setting `MDVP_TEST_OUTPUT_DIR` while installing saves jobs there without the dialog; it exists only for tests.

## Legacy package

The release pipeline produces an experimental `.pkg` for Apple silicon. It installs the command-line components and CUPS resources under `/usr/local`. It is not signed or notarized. The current post-install script tries to install the CUPS backend in `$(cups-config --serverbin)/backend`; on current macOS this resolves to `/usr/libexec/cups/backend`, which is protected by System Integrity Protection. As a result, the package does not register a working printer queue on this Mac. Do not treat this package as an installable printer until the macOS integration is redesigned and validated.

The replacement prototype is a Rust IPP adapter bound to loopback, documented in [`crates/ipp-adapter`](../../crates/ipp-adapter/README.md). `install.sh` above installs it.

For public distribution without Gatekeeper warnings, the package needs an Apple Developer ID Installer identity and notarization credentials stored as GitHub Actions secrets. Never put signing identities or private keys in the repository.
