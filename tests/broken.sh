#!/usr/bin/env bash
# Lakerek has to say what's wrong with any broken program, and never stop by itself.   bash tests/broken.sh [how many] [seed]
cd "$(dirname "$0")/.."; LAK=${LAK:-./lakerek}; [ -f "$LAK.exe" ] && LAK=$LAK.exe; case "$LAK" in /*|?:*) ;; *) LAK="$PWD/$LAK";; esac
T=$(mktemp -d); export LAKEREK_NO_ASK=1 LAK; PY=python3; $PY -c "" 2>/dev/null || PY=python
$PY tests/broken.py "$T" "${1:-300}" "${2:-1}"
# a Mac has no  timeout
if command -v timeout > /dev/null; then LIMIT="timeout 20"; else LIMIT=""; fi; export LIMIT
look() { $LIMIT "$LAK" check "$1" > "$1.said" 2>&1; c=$?; { [ $c = 0 ] || [ $c = 1 ]; } && ! grep -q panicked "$1.said" || { echo "WRONG $c $(grep -A1 panicked "$1.said" | tr '\n' ' ' | cut -c1-200)"; head -60 "$1"; }; }
export -f look; ls "$T"/*.lak | xargs -P "${AT_ONCE:-4}" -I{} bash -c 'look {}' > "$T/bad.txt"
if [ -s "$T/bad.txt" ]; then echo "WRONG broken programs"; head -80 "$T/bad.txt"; echo "::error title=broken programs ($(uname -s))::$(head -40 "$T/bad.txt" | cut -c1-300 | awk 'BEGIN{ORS="%0A"}{gsub(/%/,"%25");print}')"; rm -rf "$T"; exit 1; fi
echo "ok    ${1:-300} broken programs get an answer"; rm -rf "$T"
