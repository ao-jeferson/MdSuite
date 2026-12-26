#!/bin/sh
# Build a Debian package of the reader: package.sh <version> <output.deb>
set -eu

version=$1
output=$2
app_id=io.github.ao_jeferson.MdSuite
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cargo build --locked --release --manifest-path "$here/Cargo.toml"
target="${CARGO_TARGET_DIR:-$here/../../target}"
install -Dm 755 "$target/release/mdsuite" "$work/root/usr/bin/mdsuite"
strip "$work/root/usr/bin/mdsuite"
install -Dm 644 "$here/$app_id.desktop" "$work/root/usr/share/applications/$app_id.desktop"
install -Dm 644 "$here/../../LICENSE" "$work/root/usr/share/doc/mdsuite/copyright"

# dpkg-shlibdeps finds the packages that hold the libraries in use.
mkdir -p "$work/debian" "$work/root/DEBIAN"
printf 'Source: mdsuite\n\nPackage: mdsuite\nArchitecture: any\n' > "$work/debian/control"
depends=$(cd "$work" && dpkg-shlibdeps -O root/usr/bin/mdsuite | sed -n 's/^shlibs:Depends=//p')
cat > "$work/root/DEBIAN/control" <<CONTROL
Package: mdsuite
Version: $version
Section: text
Priority: optional
Architecture: $(dpkg --print-architecture)
Maintainer: MdSuite <ao-jeferson@users.noreply.github.com>
Homepage: https://github.com/ao-jeferson/MdSuite
Depends: $depends
Description: Native Markdown reader
 Opens a file or a whole folder, with colors, tables and an outline.
CONTROL

mkdir -p "$(dirname "$output")"
dpkg-deb --root-owner-group --build "$work/root" "$output"
