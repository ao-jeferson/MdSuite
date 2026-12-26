#!/usr/bin/env bash
# Remove everything install.sh or the MdSuite-Printer package added.
set -uo pipefail

label=io.github.ao-jeferson.mdsuite.printer
lpadmin -x Markdown_Virtual_Printer
launchctl bootout "gui/$UID/$label"
rm -f "$HOME/Library/LaunchAgents/$label.plist" "$HOME/Library/Logs/MdSuite-Printer.log"
rm -rf "$HOME/Library/Application Support/MdSuite/Printer"
if [[ -e "/Library/LaunchAgents/$label.plist" ]]; then
  sudo rm -rf "/Library/LaunchAgents/$label.plist" "/Library/Application Support/MdSuite/Printer"
  sudo pkgutil --forget "$label"
fi
echo "Removed the printer \"Markdown Virtual Printer\"."
