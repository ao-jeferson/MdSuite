# Linux packages

The `v0.1.1` release contains an experimental Debian `.deb` for x86_64. It installs the legacy CUPS backend, PPD, helper, and systemd user unit. It has not been validated on a clean host and is not the target integration. The replacement prototype is a loopback-only Rust IPP adapter described in [`crates/ipp-adapter`](../../crates/ipp-adapter/README.md); it is not packaged yet. Do not expose its port to the network.

Printer registration and desktop save-dialog behavior still require testing on supported distributions and desktop sessions.
