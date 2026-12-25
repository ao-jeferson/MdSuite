#!/usr/bin/env bash
# Xcode build phase: compile the Rust engine for the platform being built.
set -euo pipefail

case "$PLATFORM_NAME" in
  iphoneos) target=aarch64-apple-ios ;;
  iphonesimulator) target=aarch64-apple-ios-sim ;;
  macosx) target=aarch64-apple-darwin ;;
  *) echo "error: unsupported platform $PLATFORM_NAME" >&2; exit 1 ;;
esac

# Cargo also builds scripts that run on the Mac itself, and those must not link
# against the SDK that Xcode selects here.
unset SDKROOT
export PATH="$HOME/.cargo/bin:$PATH:/opt/homebrew/bin:/usr/local/bin"

cd "$SRCROOT/../.."
if ! command -v cargo >/dev/null; then
  echo "error: Rust is not installed. See https://rustup.rs" >&2
  exit 1
fi
cargo build --locked --release -p mdsuite-ffi --target "$target" || {
  echo "error: the Rust engine did not build. If the target is missing, run: rustup target add $target" >&2
  exit 1
}
