#!/usr/bin/env bash
# Build an installer for the virtual printer: package.sh <version> <output.pkg>
# $SIGN_APP and $SIGN_PKG name the Developer ID certificates. Without them the
# package only serves for tests.
set -euo pipefail

version="$1"
output="$2"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
label=io.github.ao-jeferson.mdsuite.printer
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
folder="$work/root/Library/Application Support/MdSuite/Printer"
plist="$work/root/Library/LaunchAgents/$label.plist"

cd "$root"
cargo build --locked --release -p printer-core --features desktop-ui,unix-printer --bin mdvp-agent
cargo build --locked --release -p mdvp-ipp-adapter --features unix-adapter

mkdir -p "$folder" "$(dirname "$plist")" "$(dirname "$output")"
for program in mdvp-agent mdvp-ipp-adapter; do
  install -m 0755 "${CARGO_TARGET_DIR:-target}/release/$program" "$folder/"
  if [[ -n "${SIGN_APP:-}" ]]; then
    codesign --force --options runtime --timestamp --identifier "$label.$program" \
      --sign "$SIGN_APP" "$folder/$program"
  fi
done
install -m 0755 "$here/uninstall.sh" "$folder/"
/usr/libexec/PlistBuddy \
  -c "Add :Label string $label" \
  -c "Add :ProgramArguments array" \
  -c "Add :ProgramArguments:0 string /Library/Application Support/MdSuite/Printer/mdvp-ipp-adapter" \
  -c "Add :RunAtLoad bool true" \
  -c "Add :KeepAlive bool true" \
  -c "Add :ProcessType string Interactive" "$plist" >/dev/null
chmod 0644 "$plist"

pkgbuild --root "$work/root" --scripts "$here/package-scripts" --ownership recommended \
  --identifier "$label" --version "$version" --install-location / \
  ${SIGN_PKG:+--sign "$SIGN_PKG" --timestamp} "$output"
