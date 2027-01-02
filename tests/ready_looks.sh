#!/usr/bin/env bash
# Ready-made looks, movements and parts of a page.   bash tests/ready_looks.sh
cd "$(dirname "$0")/.."; LAK=${LAK:-./lakerek}; [ -f "$LAK.exe" ] && LAK=$LAK.exe
export LAKEREK_NO_OPEN=1 LAKEREK_NO_ASK=1; T=$(mktemp -d); bad=0
say() { if [ "$1" = 0 ]; then echo "ok    $2"; else echo "WRONG $2"; bad=1; fi; }
cp examples/easy_site.lak "$T/a.lak"; cp examples/all_looks.lak "$T/b.lak"
for f in a b; do "$LAK" web "$T/$f.lak" > /dev/null 2>&1; say $? "the page $f is made"; done
has() { grep -qF -- "$2" "$T/$1.html"; say $? "$3"; }
has a '#page#page .ui-card{transition:' "a look for every card"
has a '#page#page .ui-card:hover{box-shadow:0 0 0 1px color-mix(in srgb, var(--go, currentColor)' "glow when hovered"
has a 'look: ["button", "big", "glow"], text: "Shop now"' "a button that goes somewhere"
has b '@keyframes lak-appear{' "a movement comes with the look that uses it"
! grep -qF '@keyframes lak-spin' "$T/b.html"; say $? "and the others stay out"
has b 'prefers-reduced-motion: no-preference' "nothing moves for people who want less of it"
# a spelling mistake gets the right word
fix() { printf "$1" > "$T/w.lak"; "$LAK" check "$T/w.lak" 2>&1 | grep -qF -- "$2"; say $? "$2"; }
fix 'page "x"\n  card lfit\n  end card\nend page\n' 'did you mean `lift`?'
fix 'page "x"\n  text "hi" apear\nend page\n' 'did you mean `appear`?'
fix 'look crad\n  round 3\nend look\npage "x"\n  text "a"\nend page\n' 'did you mean  look card  ?'
fix 'look card\n  gloww orange\nend look\npage "x"\n  text "a"\nend page\n' 'did you mean  glow  ?'
fix 'theme "drak"\npage "x"\n  text "a"\nend page\n' 'did you mean "dark"?'
fix 'page "x"\n  button "a" goes to\nend page\n' 'nothing after `goes to`'
# names of your own stay yours
fix 'glow = 5\nsection = 2\nhero = 3\npage "x"\n  text "a" glow\n  text section + hero\n  hero += 1\nend page\n' 'No mistakes'
for f in a b; do cp "$T/$f.lak" "$T/k"; "$LAK" format "$T/$f.lak" > /dev/null; diff -q "$T/k" "$T/$f.lak" > /dev/null; say $? "$f is tidy already"; done
rm -rf "$T"; exit $bad
