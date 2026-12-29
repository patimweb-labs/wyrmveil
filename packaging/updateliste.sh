#!/usr/bin/env bash
# Schreibt dist/update.txt: Zeile 1 die Signatur, danach Version und Prüfsummen.
# Aufruf: updateliste.sh 0.2.0 schluessel.pem
set -euo pipefail
cd "$(dirname "$0")/../dist"
version=$1 key=$2 files=
for pair in windows-x86_64=Wyrmveil-Windows-Setup.exe \
    macos-aarch64=Wyrmveil-macOS-Apple.zip macos-x86_64=Wyrmveil-macOS-Intel.zip \
    linux-x86_64-deb=Wyrmveil-Linux.deb linux-x86_64-rpm=Wyrmveil-Linux.rpm; do
    name=${pair#*=}
    sum=$(sha256sum "$name" | cut -d' ' -f1)
    files+="${files:+,}\"${pair%%=*}\":{\"name\":\"$name\",\"size\":$(stat -c %s "$name"),\"sha256\":\"$sum\"}"
done
body=$(mktemp)
trap 'rm -f "$body"' EXIT
printf '{"version":"%s","files":{%s}}' "$version" "$files" > "$body"
sign=$(openssl pkeyutl -sign -rawin -inkey "$key" -in "$body" | od -An -v -tx1 | tr -d ' \n')
[ ${#sign} = 128 ]
{ echo "$sign"; cat "$body"; } > update.txt
