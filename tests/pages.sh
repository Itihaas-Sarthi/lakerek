#!/usr/bin/env bash
# Every piece of Lakerek in the pages has to be free of mistakes.   bash tests/pages.sh
cd "$(dirname "$0")/.."; LAK=${LAK:-./lakerek}; [ -f "$LAK.exe" ] && LAK=$LAK.exe
T=$(mktemp -d); export LAKEREK_NO_ASK=1; PY=python3; $PY -c "" 2>/dev/null || PY=python
$PY tests/pages.py "$T" ./*.md; n=$(ls "$T"/*.lak | wc -l)
"$LAK" check "$T" > "$T/said.txt" 2>&1
if [ $? = 0 ] && [ "$n" -gt 20 ]; then echo "ok    the $n pieces of Lakerek in the pages"; else echo "WRONG the $n pieces of Lakerek in the pages"; grep -v "✓" "$T/said.txt" | head -40; fi
rm -rf "$T"
