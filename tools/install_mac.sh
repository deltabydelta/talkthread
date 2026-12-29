#!/bin/bash
# Moves the app that tools/release_mac.sh has built into /Applications.
set -euo pipefail
cd "$(dirname "$0")/.."
app="$PWD/target/release/bundle/macos/Talkthread.app"
codesign --verify --deep --strict "$app"
if pgrep -qf "^/Applications/Talkthread.app/Contents/MacOS/talkthread"; then
  echo "Talkthread is open. Quit it first (menu bar, Quit Talkthread), then run this again" >&2
  exit 1
fi
old="$(mktemp -d)"
[ ! -d /Applications/Talkthread.app ] || mv /Applications/Talkthread.app "$old/old"
mv "$app" /Applications/Talkthread.app # moved and not copied, so that macOS never finds a second one
rm -r "$old"
# The styles model is here already, so the app does not have to fetch it.
models="$HOME/Library/Application Support/org.talkthread.desktop/models"
mkdir -p "$models"
[ -f "$models/Qwen3.5-2B-Q4_K_M.gguf" ] || cp -c third_party/styles/Qwen3.5-2B-Q4_K_M.gguf "$models/"
echo "Installed in /Applications"
