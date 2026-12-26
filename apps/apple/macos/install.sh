#!/usr/bin/env bash
# Build MdSuite.app and copy it to /Applications (or $MDSUITE_APPS).
# With --default, also open .md files with it. Requires Xcode.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
app="${MDSUITE_APPS:-/Applications}/MdSuite.app"

# Signed for this computer only. Sharing the app needs an Apple Developer ID.
xcodebuild -quiet -project "$root/apps/apple/MdSuite.xcodeproj" -scheme MdSuite \
  -configuration Release -destination 'generic/platform=macOS' \
  -derivedDataPath "$root/build" build

rm -rf "$app"
ditto "$root/build/Build/Products/Release/MdSuite.app" "$app"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$app"
echo "Installed $app"

if [[ "${1:-}" == "--default" ]]; then
  swift "$here/set-default.swift" "$app"
fi
