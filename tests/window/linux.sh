#!/usr/bin/env bash
# Opens real windows on a pretend screen, presses keys and clicks. Needs: xvfb openbox xdotool python3
cd "$(dirname "$0")"; LAK=${LAK:-$(pwd)/../../lakerek}; W=$(mktemp -d); cp ./*.lak "$W"; cd "$W" || exit 1; bad=0
fail() { bad=1; echo "WRONG $1"; echo "::error title=window: $1::$(tail -20 "$2" | cut -c1-300 | tr '\n' ' ')"; }
Xvfb :77 -screen 0 1000x800x24 > x.txt 2>&1 & X=$!; export DISPLAY=:77; sleep 2; openbox > o.txt 2>&1 & O=$!; sleep 1
"$LAK" build draw.lak > b1 2>&1 || fail "drawing doesn't build" b1; "$LAK" build keys.lak > b2 2>&1 || fail "keys don't build" b2
LAKEREK_SHOT=$W/draw.bmp ./draw > d.txt 2>&1 & D=$!; sleep 2
N=$(xdotool search --name Drawing getwindowname 2> n.txt); [ "$N" = "Drawing नमस्ते" ] && echo "ok    title: $N" || fail "the title is '$N'" d.txt
python3 - draw.bmp > p.txt 2>&1 <<'PY' && echo "ok    picture" || fail "the picture" p.txt
import struct,sys
b=open(sys.argv[1],'rb').read(); w=struct.unpack('<i',b[18:22])[0]
at=lambda x,y:tuple(b[54+(y*w+x)*4:][:3][::-1])
want={(100,100):(235,60,60),(240,90):(60,200,90),(340,170):(250,220,60),(5,5):(0,0,0)}
wrong={k:at(*k) for k,v in want.items() if at(*k)!=v}
white=sum(at(x,y)==(255,255,255) for x in range(18,200) for y in range(18,45))
three=sum(at(x,y) not in((0,0,0),(255,255,255)) for x in range(400) for y in range(210,300))
print('wrong',wrong,'white dots in the words',white,'dots of 3D',three); sys.exit(bool(wrong) or white<150 or three<500)
PY
cat p.txt; xdotool search --name Drawing windowclose; sleep 1; kill $D 2>/dev/null
./keys > k.txt 2>&1 & sleep 2; K=$(xdotool search --name '^Keys$' | tail -1); xdotool windowactivate --sync $K; sleep .3
xdotool keydown Right; sleep .2; xdotool keyup Right; xdotool keydown a; sleep .2; xdotool keyup a; xdotool mousemove --window $K 120 80; xdotool mousedown 1; sleep .2; xdotool mouseup 1; sleep .3
grep -q '^right' k.txt && grep -q '^a' k.txt && grep -q '^click 120 80' k.txt && echo "ok    keys and mouse" || fail "keys and mouse" k.txt
# the X button ends the program by itself
wmctrl -c Keys 2>/dev/null || xdotool key --clearmodifiers alt+F4; sleep 1; pgrep -x keys > /dev/null && fail "the X button" k.txt || echo "ok    the X button"
kill $O $X; exit $bad
