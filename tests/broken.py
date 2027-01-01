# Breaks good programs in many ways, and looks if Lakerek still answers in plain words.
#   python broken.py folder how_many [seed]     writes the broken programs in the folder
import glob, pathlib, random, sys
out = pathlib.Path(sys.argv[1]); many = int(sys.argv[2]); random.seed(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
out.mkdir(parents=True, exist_ok=True)
here = pathlib.Path(__file__).resolve().parent.parent
good = [pathlib.Path(f).read_text(encoding="utf-8") for f in sorted(glob.glob(f"{here}/examples/*.lak") + glob.glob(f"{here}/tests/*.lak") + glob.glob(f"{here}/tests/servers/*.lak"))]
bits = ["function", "end", "loop", "if", "(", ")", "[", "]", "{", "}", '"', "'", ",", "=", "==", "item", "count", "as number", "gives", "own", "shared", "allow internet",
        "strict rules", "remember", 'test "x"', 'when get "/a"', "-", ".", "..", "%", "1e999", "\u00e9", "\U0001f600", "\u01c0", "try", "check", "is", "saved", "live", "thing",
        'import "x"', "page", 'window(3,3,"a")', "before each test", "needs lakerek 4", "0", "as anything", "as function", "job(", "item * 2"]
for k in range(many):
    lines = random.choice(good).split("\n")
    if random.random() < .6:
        a = random.randrange(len(lines)); lines = lines[a:a + random.randint(5, 60)]
    else:
        lines = lines[:120]
    for _ in range(random.randint(1, 5)):
        i = random.randrange(len(lines)); t = lines[i]; what = random.random(); p = random.randint(0, len(t))
        if what < .2 and len(lines) > 1: lines.pop(i)
        elif what < .35: lines.insert(i, random.choice(lines))
        elif what < .65: lines[i] = t[:p] + random.choice(bits) + t[p:]
        elif what < .8: lines[i] = t[:p] + t[p + random.randint(1, 4):]
        elif what < .9: w = t.split(" "); random.shuffle(w); lines[i] = " ".join(w)
        else: j = random.randrange(len(lines)); lines[i], lines[j] = lines[j], lines[i]
    (out / f"b{k}.lak").write_text("\n".join(lines), encoding="utf-8")
