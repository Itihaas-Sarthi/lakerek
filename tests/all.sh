#!/usr/bin/env bash
# Every test that comes with Lakerek.   bash tests/all.sh        (LAK=path/to/lakerek to test another one)
cd "$(dirname "$0")/.."; LAK=${LAK:-./lakerek}; [ -f "$LAK.exe" ] && LAK=$LAK.exe
export LAKEREK_NO_OPEN=1 LAKEREK_ADDRESS=127.0.0.1 LAK
OUT=$(mktemp -d); export OUT
one() {
  n=$(echo "$1" | tr '/' '_'); s=$SECONDS
  "$LAK" test "$1" > "$OUT/$n" 2>&1; c=$?
  sed 's/\x1b\[[0-9;]*m//g' "$OUT/$n" > "$OUT/$n.txt"
  if [ $c = 0 ]; then echo "ok    $1  $(grep -E 'passed' "$OUT/$n.txt" | tail -1)  $((SECONDS-s)) s"; else
    echo "WRONG $1"; echo "::error title=$1 ($(uname -s))::$(grep -v '^ *ok ' "$OUT/$n.txt" | head -40 | cut -c1-300 | awk 'BEGIN{ORS="%0A"}{gsub(/%/,"%25");print}')"; fi
}
export -f one
(ls tests/*.lak tests/words/*.lak tests/other/other_files.lak | grep -v "false_claims\|proofs\|buttons"; grep -l "^test " examples/*.lak projects/emberwild/server.lak | grep -v new_stuff) | xargs -P "${AT_ONCE:-4}" -I{} bash -c 'one {}' | tee "$OUT/all.txt"
# everything in one file is true and has to be proved, and everything in the other is wrong and has to be refused
other() { if [ "$1" = 0 ]; then echo "ok    $2"; else echo "WRONG $2"; echo "::error title=$2 ($(uname -s))::$(tail -30 "$3" | sed 's/\x1b\[[0-9;]*m//g' | cut -c1-300 | awk 'BEGIN{ORS="%0A"}{gsub(/%/,"%25");print}')"; fi | tee -a "$OUT/all.txt"; }
"$LAK" prove tests/proofs.lak > "$OUT/p" 2>&1; other $? "every true claim is proved" "$OUT/p"
"$LAK" prove tests/false_claims.lak > "$OUT/f" 2>&1; [ $? != 0 ] && grep -q "^25 mistakes" "$OUT/f"; other $? "every false claim is refused" "$OUT/f"
for f in tests/buttons.lak tests/other/js_page.lak examples/shapes3d.lak projects/emberwild/emberwild.lak; do cp "$f" "$OUT/keep.lak"; (cd "$(dirname "$f")" && "$( [ -f "$OLDPWD/lakerek.exe" ] && echo "$OLDPWD/lakerek.exe" || echo "$OLDPWD/lakerek")" js "$(basename "$f")") > "$OUT/j" 2>&1; other $? "a page from $f" "$OUT/j"; done
# whole programs: what they print has to be what's in the .txt beside them, also without the quick code
for f in tests/programs/*.lak; do for plain in "" 1; do n="$f${plain:+, the plain way}"
  if [ -n "$plain" ]; then LAKEREK_PLAIN=1 "$LAK" run "$f" > "$OUT/r" 2>&1; else "$LAK" run "$f" > "$OUT/r" 2>&1; fi
  tr -d '\r' < "$OUT/r" | diff "${f%.lak}.txt" - > "$OUT/d" 2>&1; other $? "$n" "$OUT/d"; done; done
# every piece of Lakerek in the pages
bash tests/pages.sh | tee -a "$OUT/all.txt"
bash tests/page_helpers.sh | tee -a "$OUT/all.txt"
bash tests/ready_looks.sh | tee -a "$OUT/all.txt"
bash tests/broken.sh 200 | tee -a "$OUT/all.txt"
# (a Mac's old bash can't read a  case  inside  $( ) )
case "$LAK" in /*|?:*) FULL=$LAK;; *) FULL="$PWD/${LAK#./}";; esac
LAK="$FULL" bash tests/trust.sh | tee -a "$OUT/all.txt"
# the helper for code editors and the debugger need node
if command -v node > /dev/null; then bash tests/editor/all.sh > "$OUT/e" 2>&1; other $? "help for code editors, and the debugger" "$OUT/e"; fi
# programs from Python and JavaScript turned into Lakerek, and Lakerek libraries used from C# and Rust
{ command -v node && { command -v python3 || command -v python; }; } > /dev/null && { LAK="$LAK" bash tests/convert/all.sh > "$OUT/c" 2>&1; other $? "programs turned into Lakerek, and libraries for other languages" "$OUT/c"; }
! grep -q "^WRONG" "$OUT/all.txt"
