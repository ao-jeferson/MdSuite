#!/bin/sh
# Install the Linux reader for the current user. With --default, it also opens
# .md files.
set -eu

app_id=io.github.ao_jeferson.MdSuite
here=$(cd "$(dirname "$0")" && pwd)
bin="$HOME/.local/bin"
applications="${XDG_DATA_HOME:-$HOME/.local/share}/applications"

cargo build --locked --release --manifest-path "$here/Cargo.toml"
target="${CARGO_TARGET_DIR:-$here/../../target}"
mkdir -p "$bin" "$applications"
install -m 755 "$target/release/mdsuite" "$bin/mdsuite"
# A desktop session may not have ~/.local/bin in its path.
sed "s|^Exec=mdsuite|Exec=\"$bin/mdsuite\"|" "$here/$app_id.desktop" \
    > "$applications/$app_id.desktop"
if command -v update-desktop-database > /dev/null; then
    update-desktop-database "$applications"
fi
if [ "${1:-}" = --default ]; then
    xdg-mime default "$app_id.desktop" text/markdown
fi
echo "MdSuite installed in $bin/mdsuite"
