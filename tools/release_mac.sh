#!/bin/bash
# Builds the Mac app, signs it, and tries the packed models, because packing and signing bring rules of their own.
# Usage: tools/release_mac.sh [--install]
set -euo pipefail
cd "$(dirname "$0")/.."
here="$PWD"
export PATH="$(rustup run stable rustc --print sysroot)/bin:$here/target/tools/bin:$PATH"
# Without this the programs would carry the folder names of this computer in their messages.
export RUSTFLAGS="--remap-path-prefix=$HOME=/home --remap-path-prefix=$HOME/.cargo/registry/src=/crates --remap-path-prefix=$PWD=/talkthread"
export CFLAGS="-ffile-prefix-map=$HOME=/home" CXXFLAGS="-ffile-prefix-map=$HOME=/home"
export MACOSX_DEPLOYMENT_TARGET=14.2 # the first macOS that lets a program hear the others in a meeting
[ -x target/tools/bin/cargo-tauri ] || cargo install tauri-cli --version "^2" --locked --root target/tools
tools/fetch_models.sh
tools/signature.sh
python tools/licences.py | head -1

cargo build --release -p ears -p editor
mkdir -p target/helpers
for helper in ears editor; do cp "target/release/$helper" "target/helpers/$helper-aarch64-apple-darwin"; done
(cd crates/app && cargo tauri build --config tauri.pack.json)
app="$here/target/release/bundle/macos/Talkthread.app"

# codesign looks for keys in the keychains on the user's list. A home of its own gives it another list for this moment.
home="$(mktemp -d)"
trap 'rm -r "$home"' EXIT
mkdir -p "$home/Library/Preferences" "$home/Library/Keychains"
keys="$here/signature/keys.keychain-db"
HOME="$home" security list-keychains -d user -s "$keys"
HOME="$home" security unlock-keychain -p "$(cat signature/password)" "$keys"
sign() { HOME="$home" codesign --force --options runtime -s "$(cat signature/name)" "$@"; }
sign "$app/Contents/MacOS/ears"
sign "$app/Contents/MacOS/editor"
sign --entitlements crates/app/Entitlements.plist "$app"
codesign --verify --deep --strict "$app"
python tools/speech_test.py "$app"
tools/pack_dmg.sh "$app" target/Talkthread.dmg

[ "${1:-}" != --install ] || tools/install_mac.sh
