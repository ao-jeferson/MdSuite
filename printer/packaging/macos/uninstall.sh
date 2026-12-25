#!/usr/bin/env bash
# Remove everything install.sh added.
set -uo pipefail

label=io.github.ao-jeferson.mdsuite.printer
lpadmin -x Markdown_Virtual_Printer
launchctl bootout "gui/$UID/$label"
rm -f "$HOME/Library/LaunchAgents/$label.plist" "$HOME/Library/Logs/MdSuite-Printer.log"
rm -rf "$HOME/Library/Application Support/MdSuite/Printer"
echo "Removed the printer \"Markdown Virtual Printer\"."
