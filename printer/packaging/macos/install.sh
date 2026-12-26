#!/usr/bin/env bash
# Install the virtual printer for the current user, without sudo.
# With --default, also make it the default printer.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
label=io.github.ao-jeferson.mdsuite.printer
queue=Markdown_Virtual_Printer
uri=ipp://127.0.0.1:8631/ipp/print/mdvp_report
folder="$HOME/Library/Application Support/MdSuite/Printer"
plist="$HOME/Library/LaunchAgents/$label.plist"
log="$HOME/Library/Logs/MdSuite-Printer.log"

cd "$root"
cargo build --locked --release -p printer-core --features desktop-ui,unix-printer --bin mdvp-agent
cargo build --locked --release -p mdvp-ipp-adapter --features unix-adapter

launchctl bootout "gui/$UID/$label" 2>/dev/null || true
for _ in $(seq 50); do
  launchctl print "gui/$UID/$label" >/dev/null 2>&1 || break
  sleep 0.1
done
if lsof -nP -iTCP:8631 -sTCP:LISTEN >/dev/null; then
  echo "Port 8631 is in use by another program." >&2
  exit 1
fi

mkdir -p "$folder" "$(dirname "$plist")" "$(dirname "$log")"
install -m 0755 "${CARGO_TARGET_DIR:-target}/release/mdvp-agent" \
  "${CARGO_TARGET_DIR:-target}/release/mdvp-ipp-adapter" "$folder/"
rm -f "$plist"
/usr/libexec/PlistBuddy \
  -c "Add :Label string $label" \
  -c "Add :ProgramArguments array" \
  -c "Add :ProgramArguments:0 string $folder/mdvp-ipp-adapter" \
  -c "Add :RunAtLoad bool true" \
  -c "Add :KeepAlive bool true" \
  -c "Add :ProcessType string Interactive" \
  -c "Add :StandardErrorPath string $log" "$plist" >/dev/null
if [[ -n "${MDVP_TEST_OUTPUT_DIR:-}" ]]; then
  /usr/libexec/PlistBuddy -c "Add :EnvironmentVariables dict" \
    -c "Add :EnvironmentVariables:MDVP_TEST_OUTPUT_DIR string $MDVP_TEST_OUTPUT_DIR" "$plist"
fi
launchctl bootstrap "gui/$UID" "$plist"

for _ in $(seq 100); do
  nc -z 127.0.0.1 8631 2>/dev/null && break
  sleep 0.1
done
# A job that fails is dropped, so it never stops the queue.
lpadmin -p "$queue" -E -D "Markdown Virtual Printer" -v "$uri" -m everywhere \
  -o printer-is-shared=false -o printer-error-policy=abort-job
echo "Installed the printer \"Markdown Virtual Printer\"."

if [[ "${1:-}" == "--default" ]]; then
  lpoptions -d "$queue" >/dev/null
  lpstat -d
fi
