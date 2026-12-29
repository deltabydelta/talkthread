#!/bin/bash
# Packs an app into a disk image: people open it and drag the app to Applications. No window appears while it is made.
# Usage: tools/pack_dmg.sh APP.app IMAGE.dmg
set -euo pipefail
folder="$(mktemp -d)"
trap 'rm -r "$folder"' EXIT
cp -Rc "$1" "$folder/"
ln -s /Applications "$folder/Applications"
hdiutil create -quiet -ov -volname "$(basename "$1" .app)" -srcfolder "$folder" -format ULFO "$2"
echo "Packed $2, $(du -h "$2" | cut -f1 | tr -d ' ')"
