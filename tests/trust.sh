#!/usr/bin/env bash
# strict rules, allow, needs, coverage and audit:   bash tests/trust.sh
cd "$(dirname "$0")/.."; LAK=${LAK:-$PWD/lakerek}; [ -f "$LAK.exe" ] && LAK=$LAK.exe; T=$(mktemp -d); cd "$T" || exit 1; bad=0; export LAKEREK_NO_ASK=1 LAKEREK_NO_OPEN=1
# says <what> <text it has to say> <command>
says() { local w="$1" t="$2"; shift 2; "$@" > out.txt 2>&1; if grep -qF -- "$t" out.txt; then echo "ok    $w"; else echo "WRONG $w"; cat out.txt; bad=1; fi; }
printf 'needs lakerek 99\nprint 1\n' > a.lak; says "needs a newer Lakerek" "This program needs Lakerek 99" "$LAK" check a.lak
printf 'needs lakerek 4\nprint 1\n' > a.lak; says "needs this Lakerek" "No mistakes" "$LAK" check a.lak
printf 'needs lakerek 3\nprint 1\n' > a.lak; says "written when places counted from 1" "Lakerek 4 counts from 0" "$LAK" check a.lak
printf 'allow nothing\nsave "a.txt", "x"\n' > a.lak; says "allow nothing" '`save` uses files on this computer' "$LAK" check a.lak
printf 'allow internet\nremember("x", 1)\n' > a.lak; says "allow, with one of Lakerek's own words" '`remember` uses files on this computer' "$LAK" check a.lak
printf 'function peek =\n  return fetch("https://example.com")\nend function\n' > pack.lak
printf 'allow files\nimport "pack.lak"\nprint peek()\n' > a.lak; says "allow, for the files it imports too" '`fetch` uses the internet' "$LAK" check a.lak
printf 'allow files, internet\nsave "a.txt", "x"\nprint "{exists("a.txt")}"\n' > a.lak; says "what's allowed works" "true" "$LAK" run a.lak
printf 'strict rules\nfunction tax price = price * 0.18\nprint tax(3)\n' > a.lak; says "strict rules: kinds" 'what kind `price` is' "$LAK" check a.lak
printf 'strict rules\nfunction tax price as number gives number = price * 0.18\nprint tax(100)\n' > a.lak; says "strict rules: fine" "18" "$LAK" run a.lak
printf 'function pick n as number gives text =\n  if n > 5\n    return "big"\n  end if\n  return "small"\nend function\ncalls = 0\nbefore each test\n  calls = calls + 1\nend before\ntest "small ones"\n  expect pick(2) = "small"\nend test\ntest "before runs for each"\n  expect calls = 2\nend test\n' > a.lak
says "before each test" "2 passed" "$LAK" test a.lak
says "coverage" "The tests ran 2 of 3 lines (66%)" "$LAK" test a.lak --cover
says "coverage says which line" "not tested: line 3" "$LAK" test a.lak --cover
says "coverage that's too low" "less than the 80%" "$LAK" test a.lak --cover --need 80
"$LAK" test a.lak --cover --need 60 > /dev/null 2>&1; [ $? = 0 ] && echo "ok    enough coverage" || { echo "WRONG enough coverage"; bad=1; }
says "coverage of a folder" "a.lak" "$LAK" test . --cover
printf 'thing user has id = 0, name = ""\npassword = "hunter2hunter2"\nwho = "x"\nopen_database "a.db"\nrows = db_read(user, "where name = ?", who)\nprint rows, password\nprint fetch("http://example.com")\n' > a.lak
says "audit: a password in the program" "looks like a password" "$LAK" audit a.lak
says "audit: a link that isn't locked" "isn't locked" "$LAK" audit a.lak
says "audit: what it touches" "allow internet, database" "$LAK" audit a.lak
"$LAK" audit a.lak --sbom p.json > /dev/null 2>&1; says "a list of its parts" '"bomFormat":"CycloneDX"' cat p.json
printf 'print x\n' > a.lak; "$LAK" check . --sarif f.sarif > /dev/null 2>&1; says "a list of mistakes for GitHub" '"startLine":1' cat f.sarif
rm -rf "$T"; exit $bad
