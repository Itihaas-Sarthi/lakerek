#!/usr/bin/env bash
# Real programs in Python, JavaScript and TypeScript: each one runs, gets turned into Lakerek, runs again,
# and has to print exactly the same. Then the C# and Rust files that `lakerek library` makes are tried for real.
#   bash tests/convert/all.sh        (LAK=path/to/lakerek to test another one)
here=$(cd "$(dirname "$0")" && pwd)
LAK=${LAK:-$here/../../lakerek}; [ -f "$LAK.exe" ] && LAK=$LAK.exe
LAK=$(cd "$(dirname "$LAK")" && pwd)/$(basename "$LAK")
export LAK here LAKEREK_NO_OPEN=1 LAKEREK_ADDRESS=127.0.0.1 PYTHONIOENCODING=utf-8 PYTHONUTF8=1 PYTHONDONTWRITEBYTECODE=1
PY=; for p in python3 python; do "$p" -c 'import sys; sys.exit(sys.version_info < (3, 8))' > /dev/null 2>&1 < /dev/null && PY=$p && break; done
NODE=; node -e 0 > /dev/null 2>&1 < /dev/null && NODE=node
export PY NODE
OUT=$(mktemp -d); export OUT
trap 'rm -rf "$OUT"' EXIT

one() {
  f=$(basename "$1"); base=${f%.*}; d="$OUT/$f"; mkdir -p "$d"; cp "$1" "$d"; cd "$d" || exit 1
  case "$f" in
    *.py) [ -z "$PY" ] && { echo "skip  $f, there's no Python here"; return; }; run=("$PY" "$f") ;;
    *.ts) [ -z "$NODE" ] && { echo "skip  $f, there's no Node here"; return; }
      node --experimental-transform-types -e 0 > /dev/null 2>&1 < /dev/null || { echo "skip  $f, this Node is too old for TypeScript"; return; }
      run=(node --experimental-transform-types --no-warnings "$f") ;;
    *) [ -z "$NODE" ] && { echo "skip  $f, there's no Node here"; return; }; run=(node "$f") ;;
  esac
  "${run[@]}" < /dev/null 2>&1 | tr -d '\r' > wanted
  "$LAK" convert "$f" < /dev/null > said 2>&1; c=$?
  "$LAK" run "$base.lak" < /dev/null 2>&1 | tr -d '\r' > got
  lines=$(grep -o '[0-9]* lines\? of [0-9]*' said)
  if [ $c = 0 ] && [ -s wanted ] && ! grep -q TODO "$base.lak" && cmp -s wanted got; then echo "ok    $f  ($lines)"
  else echo "WRONG $f  ($lines)"; grep -A2 TODO "$base.lak" | head -12; diff wanted got | head -20; fi
}
export -f one
ls "$here"/*.py "$here"/*.js "$here"/*.ts | xargs -P "${AT_ONCE:-4}" -I{} bash -c 'one {}' | tee "$OUT/all.txt"

# servers: the routes of Express and Flask. The same questions go to the old program and to the new one
web() { # which, port, file, the old program
  [ -z "$NODE" ] && { echo "skip  $3, there's no Node here"; return; }
  d="$OUT/web_$1"; mkdir -p "$d/node_modules/express"; cp "$here"/web/* "$d"; cp "$here/web/express.js" "$d/node_modules/express/index.js"; cd "$d" || return
  "$LAK" convert "$3" < /dev/null > said 2>&1; base=${3%.*}
  "$LAK" build "$base.lak" < /dev/null > built 2>&1
  new=./$base; [ -f "$new.exe" ] && new=$new.exe
  node ask.mjs "$2" "$1" "${@:4}" < /dev/null > wanted; node ask.mjs "$2" "$1" "$new" < /dev/null > got
  if [ -s wanted ] && ! grep -q 'no answer' wanted && ! grep -q TODO "$base.lak" && cmp -s wanted got; then echo "ok    $3 answers the same ($(grep -c . wanted) questions)"
  else echo "WRONG $3"; grep -A2 TODO "$base.lak" | head; tail -5 built; diff wanted got | head -20; fi
}
(web notes 4951 notes_api.js node notes_api.js) > "$OUT/web1" & one=$!
if [ -n "$PY" ]; then (web bills 4952 bills_api.py "$PY" bills_api.py) > "$OUT/web2"; else echo "skip  bills_api.py, there's no Python here" > "$OUT/web2"; fi
wait $one
cat "$OUT/web1" "$OUT/web2" | tee -a "$OUT/all.txt"

# lines that can't be turned into Lakerek have to say so, and never turn into something wrong
(
  mkdir -p "$OUT/hard"; cp "$here"/hard/* "$OUT/hard"; cd "$OUT/hard" || exit 1
  for f in *.py *.js; do
    "$LAK" convert "$f" < /dev/null > said 2>&1
    want=$(grep -c '\(#\|//\) HARD' "$f"); got=$(grep -c '# TODO' "${f%.*}.lak")
    if [ "$want" = "$got" ]; then echo "ok    $f leaves $got things for a person"; else echo "WRONG $f leaves $got things for a person, not $want"; grep -A1 '# TODO' "${f%.*}.lak"; fi
  done
  # a file that's there already is never written over
  "$LAK" convert hard.py < /dev/null > said 2>&1
  if [ -f hard-2.lak ]; then echo "ok    a .lak that's there already is left alone"; else echo "WRONG a .lak that's there already"; cat said; fi
) | tee -a "$OUT/all.txt"

# the files for C# and Rust
(
  mkdir -p "$OUT/lib"; cp "$here"/library/* "$OUT/lib"; cd "$OUT/lib" || exit 1
  if ! "$LAK" library shop_prices.lak < /dev/null > said 2>&1; then echo "WRONG lakerek library"; cat said; exit; fi
  cp use.cs use.rs shop_prices_library; cd shop_prices_library || exit 1
  say() { if [ "$(tail -1 answer | tr -d '\r')" = ok ]; then echo "ok    the library from $1"; else echo "WRONG the library from $1"; head -20 answer; fi; }
  if rustc --version > /dev/null 2>&1; then rustc --edition 2021 -o use_rust.exe use.rs > answer 2>&1 && ./use_rust.exe > answer 2>&1; say Rust; else echo "skip  the library from Rust, there's no rustc here"; fi
  csc=$(ls /c/Windows/Microsoft.NET/Framework64/v4*/csc.exe 2> /dev/null | tail -1)
  if [ -n "$(dotnet --list-sdks 2> /dev/null)" ]; then
    mkdir net; cp use.cs ShopPrices.cs net; v=$(dotnet --version | cut -d. -f1)
    echo "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType><TargetFramework>net$v.0</TargetFramework></PropertyGroup></Project>" > net/use.csproj
    (cd net && dotnet build -v q --nologo -o out > ../answer 2>&1 && cp ../*shop_prices.* out && dotnet out/use.dll > ../answer 2>&1); say "C# (.NET $v)"
  elif [ -n "$csc" ]; then "$csc" -nologo -platform:x64 -codepage:65001 -out:use_cs.exe use.cs ShopPrices.cs > answer 2>&1; ./use_cs.exe > answer 2>&1; say "C# (.NET Framework)"
  else echo "skip  the library from C#, there's no dotnet here"; fi
) | tee -a "$OUT/all.txt"
! grep -q "^WRONG" "$OUT/all.txt"
