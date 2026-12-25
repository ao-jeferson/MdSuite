#!/usr/bin/env bash
# Build MdSuite.app and copy it to /Applications (or $MDSUITE_APPS).
# With --default, also open .md files with it.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
apps="${MDSUITE_APPS:-/Applications}"
app="$apps/MdSuite.app"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

cd "$root"
cargo build --locked --release -p mdsuite-reader
version="$(sed -n 's/^version = "\(.*\)"/\1/p' apps/reader/Cargo.toml | head -1)"

contents="$work/MdSuite.app/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources" "$work/MdSuite.iconset"
install -m 0755 "${CARGO_TARGET_DIR:-target}/release/mdsuite-reader" "$contents/MacOS/"
sed "s/VERSION/$version/" "$here/Info.plist" > "$contents/Info.plist"
for size in 16 32 128 256 512; do
  sips -z $size $size "$here/icon.png" --out "$work/MdSuite.iconset/icon_${size}x$size.png" >/dev/null
  sips -z $((size * 2)) $((size * 2)) "$here/icon.png" --out "$work/MdSuite.iconset/icon_${size}x$size@2x.png" >/dev/null
done
iconutil -c icns "$work/MdSuite.iconset" -o "$contents/Resources/MdSuite.icns"
# Signed for this computer only. Sharing the app needs an Apple Developer ID.
codesign --force --sign - "$work/MdSuite.app"

rm -rf "$app"
ditto "$work/MdSuite.app" "$app"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$app"
echo "Installed $app"

if [[ "${1:-}" == "--default" ]]; then
  swift "$here/set-default.swift" "$app"
fi
