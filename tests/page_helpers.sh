#!/usr/bin/env bash
# A page only gets the helpers it uses. Each of these words is used on its own here, and its helper has to be in the page.
#   bash tests/page_helpers.sh        (LAK=path/to/lakerek to test another one)
cd "$(dirname "$0")/.."; LAK=${LAK:-$PWD/lakerek}; [ -f "$LAK.exe" ] && LAK=$LAK.exe; case "$LAK" in /*|?:*) ;; *) LAK="$PWD/$LAK";; esac
T=$(mktemp -d); cd "$T" || exit 1; export LAKEREK_NO_OPEN=1 LAKEREK_NO_ASK=1; bad=""
while IFS='|' read -r word helper line; do
  printf '%s\n' "$line" > a.lak; rm -f a.html; "$LAK" web a.lak > said.txt 2>&1
  grep -qE "(^|[ ,])(function )?$helper( = |\()" a.html 2> /dev/null && grep -qE "(const |, |function )$helper( = |\()" a.html || bad="$bad $word"
done <<'WORDS'
min|min2|print(min(3, 9))
max|max2|print(max(3, 9))
upper|tupper|print(upper("abc"))
lower|tlower|print(lower("ABC"))
trim|ttrim|print(trim("  hi  "))
ceiling|ceiling|print(ceiling(2.1))
seconds|seconds|print(seconds > 5)
mix|mix3|print(mix(0, 10, 0.5))
letter_code|lw_code|print(letter_code("A"))
letter_from|lw_char|print(letter_from(65))
WORDS
rm -rf "$T"
if [ -z "$bad" ]; then echo "ok    a page gets every helper it uses"; else echo "WRONG a page gets every helper it uses. Missing for:$bad"; exit 1; fi
