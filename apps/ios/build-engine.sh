#!/usr/bin/env bash
# Xcode build phase: compile the Rust engine for the platform being built.
set -euo pipefail

case "$PLATFORM_NAME" in
  iphoneos) target=aarch64-apple-ios ;;
  iphonesimulator) target=aarch64-apple-ios-sim ;;
  *) echo "error: unsupported platform $PLATFORM_NAME" >&2; exit 1 ;;
esac

# A clean environment keeps Xcode's iOS SDK variables away from the build
# scripts that Cargo runs on the Mac itself.
path="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin"
run() { env -i HOME="$HOME" PATH="$path" IPHONEOS_DEPLOYMENT_TARGET="$IPHONEOS_DEPLOYMENT_TARGET" "$@"; }

cd "$SRCROOT/../.."
if ! run cargo --version >/dev/null 2>&1; then
  echo "error: Rust is not installed. See https://rustup.rs" >&2
  exit 1
fi
run cargo build --locked --release -p mdsuite-ffi --target "$target" || {
  echo "error: the Rust engine did not build. If the target is missing, run: rustup target add $target" >&2
  exit 1
}
