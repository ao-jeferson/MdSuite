#!/usr/bin/env bash
# Build a disk image with MdSuite.app: package.sh <version> <output.dmg>
# $SIGN_APP names the Developer ID certificate. Without it the image only serves
# for tests.
set -euo pipefail

version="$1"
output="$2"
root="$(cd "$(dirname "$0")/../../.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

xcodebuild -quiet -project "$root/apps/apple/MdSuite.xcodeproj" -scheme MdSuite \
  -configuration Release -destination 'generic/platform=macOS' \
  -derivedDataPath "$root/build" MARKETING_VERSION="$version" CURRENT_PROJECT_VERSION="$version" build
ditto "$root/build/Build/Products/Release/MdSuite.app" "$work/image/MdSuite.app"
ln -s /Applications "$work/image/Applications"
if [[ -n "${SIGN_APP:-}" ]]; then
  codesign --force --options runtime --timestamp --sign "$SIGN_APP" "$work/image/MdSuite.app"
fi
codesign --verify --deep --strict "$work/image/MdSuite.app"

mkdir -p "$(dirname "$output")"
hdiutil create -quiet -volname MdSuite -srcfolder "$work/image" -format UDZO -ov "$output"
if [[ -n "${SIGN_APP:-}" ]]; then
  codesign --timestamp --sign "$SIGN_APP" "$output"
fi
