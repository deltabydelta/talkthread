#!/bin/bash
# Everything that has to pass before a commit: form, warnings, tests, and both pages in a Chrome without a window.
# Usage: tools/check.sh [folder for pictures of the pages]
set -euo pipefail
cd "$(dirname "$0")/.."
command -v cargo >/dev/null || PATH="$(rustup run stable rustc --print sysroot)/bin:$PATH"
cargo fmt --check
cargo clippy --quiet --all-targets -- --deny warnings
cargo test --quiet
node tools/pages.mjs "$@"
