#!/usr/bin/env bash
# Opens a real window on a Mac, and looks at the picture in it
cd "$(dirname "$0")"; LAK=${LAK:-$(pwd)/../../lakerek}; W=$(mktemp -d); cp ./*.lak "$W"; cd "$W" || exit 1; bad=0
fail() { bad=1; echo "WRONG $1"; echo "::error title=window: $1::$(tail -20 "$2" | cut -c1-300 | tr '\n' ' ')"; }
"$LAK" build draw.lak > b1 2>&1 || fail "drawing doesn't build" b1
LAKEREK_SHOT=$W/draw.bmp ./draw > d.txt 2>&1 & D=$!; sleep 4
python3 - draw.bmp > p.txt 2>&1 <<'PY' && echo "ok    picture" || fail "the picture" p.txt
import struct,sys
b=open(sys.argv[1],'rb').read(); w=struct.unpack('<i',b[18:22])[0]
at=lambda x,y:tuple(b[54+(y*w+x)*4:][:3][::-1])
want={(100,100):(235,60,60),(240,90):(60,200,90),(340,170):(250,220,60),(5,5):(0,0,0)}
wrong={k:at(*k) for k,v in want.items() if at(*k)!=v}
white=sum(min(at(x,y))>240 for x in range(18,200) for y in range(18,45))
three=sum(at(x,y) not in((0,0,0),(255,255,255)) for x in range(400) for y in range(210,300))
print('wrong',wrong,'white dots in the words',white,'dots of 3D',three); sys.exit(bool(wrong) or white<100 or three<500)
PY
cat p.txt d.txt
# is the window really on the screen, with the picture in it?
cat > w.swift <<'SW'
import CoreGraphics
let l = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]]
for w in l where (w["kCGWindowOwnerName"] as? String) == "draw" { print("window", w["kCGWindowBounds"]!) }
SW
swift w.swift > w.txt 2>&1; grep -q '^window' w.txt && echo "ok    the window is on the screen: $(tr '\n' ' ' < w.txt)" || fail "no window on the screen" w.txt
screencapture -x s.png 2>/dev/null && sips -Z 500 s.png --out s.png > /dev/null 2>&1; [ -f s.png ] && echo "::notice title=mac screen::$(base64 < s.png | tr -d '\n' | head -c 60000)"
kill $D; exit $bad
