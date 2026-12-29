#!/bin/bash
# Makes a signature for this Mac, once. macOS ties the permissions of an app to its signature. With a signature that
# stays the same, the microphone and the Accessibility switch survive an update.
#
# Everything lies in the folder signature/, which git ignores: the certificate, its key in a keychain of its own, and
# the password of that keychain. The keychains of the user are not touched. Other Macs do not trust this signature. To
# give the app to other people, a paid one from Apple is needed.
set -euo pipefail
cd "$(dirname "$0")/.."
home="$PWD/signature"
[ ! -f "$home/name" ] || exit 0
umask 077
rm -rf "$home" # what an earlier try left behind
mkdir -p "$home"
work="$(mktemp -d)"
trap 'rm -r "$work"' EXIT
openssl rand -hex 24 > "$home/password"
pass="$(cat "$home/password")"
cat > "$work/request" <<'EOF'
[req]
distinguished_name = who
x509_extensions = use
prompt = no
[who]
CN = Talkthread on this Mac
[use]
basicConstraints = critical, CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
EOF
/usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 7300 -config "$work/request" -keyout "$work/key" -out "$home/certificate.pem" 2>/dev/null
/usr/bin/openssl pkcs12 -export -inkey "$work/key" -in "$home/certificate.pem" -out "$work/both.p12" -passout "pass:$pass"
security create-keychain -p "$pass" "$home/keys.keychain-db"
security set-keychain-settings "$home/keys.keychain-db"
security import "$work/both.p12" -f pkcs12 -k "$home/keys.keychain-db" -P "$pass" -T /usr/bin/codesign > /dev/null
security set-key-partition-list -S apple-tool:,apple: -s -k "$pass" "$home/keys.keychain-db" > /dev/null
/usr/bin/openssl x509 -in "$home/certificate.pem" -noout -fingerprint -sha1 | sed 's/.*=//; s/://g' > "$home/name"
echo "Made a signature for this Mac in $home"
