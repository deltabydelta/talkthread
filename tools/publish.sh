#!/bin/bash
# Puts this version on GitHub: the code without the private notes, the app as a download, and the entry for Homebrew.
# Usage: tools/publish.sh         prepares and checks everything, and nothing leaves this Mac
#        tools/publish.sh --go    does the same and sends it
#
# The files that stay here are named in .gitattributes (export-ignore). GitHub gets a history of its own with one commit
# for each version, because the history of this folder holds private notes. Words that must never go out stand in
# .claude/private-words, one on each line.
set -euo pipefail
cd "$(dirname "$0")/.."
name=talkthread app=Talkthread
about="Speak, and the words appear at your cursor in any Mac app. It also writes down whole meetings. Everything stays on your Mac."
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
dmg="$PWD/target/$app.dmg" words="$PWD/.claude/private-words"
stop() { echo "$*" >&2; exit 1; }
[ -z "$(git status --porcelain)" ] || stop "There are changes that are not saved in git"
[ -s "$words" ] || stop "The list of private words is missing"
who="$(gh api user --jq .login)"
mail="$(gh api user --jq '"\(.id)+\(.login)@users.noreply.github.com"')"
git() { command git -c user.name="$who" -c user.email="$mail" -c credential.helper= -c credential.helper='!gh auth git-credential' "$@"; }
# A version is packed and sent once. When only the page or a document changed, the download stays as it is and no image is needed.
out="$(gh release view "v$version" --repo "$who/$name" --json assets --jq '.assets[0].digest' 2>/dev/null | sed 's/^sha256://' || true)"
[ -n "$out" ] || [ -f "$dmg" ] || stop "Build the app first: tools/release_mac.sh"
work="$(mktemp -d)"
trap 'hdiutil detach -quiet "$work/image" 2>/dev/null || true; rm -rf "$work"' EXIT

# The app in the image: the right version, a good signature, nothing private
if [ -z "$out" ]; then
  mkdir "$work/image"
  hdiutil attach -quiet -nobrowse -readonly -mountpoint "$work/image" "$dmg"
  packed="$work/image/$app.app"
  [ "$(defaults read "$packed/Contents/Info.plist" CFBundleShortVersionString)" = "$version" ] || stop "The image holds another version"
  codesign --verify --deep --strict "$packed"
  # The speech model has a public list of words of its own, with names of cities.
  ! LC_ALL=C grep -raliFf "$words" --exclude=whisper.bin "$packed" || stop "These files of the app hold a private word"
  hdiutil detach -quiet "$work/image"
fi

# The code
fetch() { # repository, folder: what is on GitHub already, or an empty start
  if gh repo view "$who/$1" --json name > /dev/null 2>&1; then git clone -q "https://github.com/$who/$1.git" "$2"; else git init -q -b main "$2"; fi
}
fetch "$name" "$work/code"
find "$work/code" -mindepth 1 -maxdepth 1 ! -name .git -exec rm -rf {} +
command git archive HEAD | tar -x -C "$work/code"
! LC_ALL=C grep -rliFf "$words" --exclude-dir=.git "$work/code" || stop "These files hold a private word"
git -C "$work/code" add -A
git -C "$work/code" diff --cached --quiet || git -C "$work/code" commit -qm "$app $version${out:+, documents}"
notes="$(awk -v v="## $version " 'index($0, v) == 1 { on = 1; next } /^## / { on = 0 } on' CHANGELOG.md)"
[ -n "$notes" ] || stop "CHANGELOG.md says nothing about $version"

# Homebrew: the tap is the repository homebrew-tap of the same account
sum="${out:-$(shasum -a 256 "$dmg" | cut -d' ' -f1)}"
fetch homebrew-tap "$work/tap"
mkdir -p "$work/tap/Casks"
sed -e "s/@version@/$version/" -e "s/@sum@/$sum/" -e "s/@who@/$who/g" tools/cask.rb > "$work/tap/Casks/$name.rb"
git -C "$work/tap" add -A
git -C "$work/tap" diff --cached --quiet || git -C "$work/tap" commit -qm "$app $version"

# Every commit that goes out carries the address that GitHub gives, never a private one
for part in code tap; do
  [ -z "$(git -C "$work/$part" log --all --format='%ae%n%ce' | sort -u | grep -v '@users.noreply.github.com$' || true)" ] || stop "A commit in $part holds a private mail address"
done

image="the image that is public already"
[ -n "$out" ] || image="an image of $(du -h "$dmg" | cut -f1 | tr -d ' ')"
echo "$app $version is ready for $who: $(git -C "$work/code" ls-files | wc -l | tr -d ' ') files, $image"
if [ "${1:-}" != --go ]; then
  rm -rf "target/public" && mkdir -p target/public
  cp -R "$work/code" target/public/code && cp "$work/tap/Casks/$name.rb" target/public/
  echo "Nothing was sent. Look at it in target/public"
  exit 0
fi
gh repo view "$who/$name" --json name > /dev/null 2>&1 || gh repo create "$who/$name" --public --description "$about"
git -C "$work/code" push -q "https://github.com/$who/$name.git" main
[ -n "$out" ] || gh release create "v$version" "$dmg" --repo "$who/$name" --target main --title "$app $version" --notes "$notes"
git -C "$work/tap" push -q "https://github.com/$who/homebrew-tap.git" HEAD
echo "Sent. https://github.com/$who/$name"
