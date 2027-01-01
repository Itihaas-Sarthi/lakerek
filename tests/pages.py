# Takes every  ```lakerek  piece out of the pages (.md), and writes each to a file of its own:   python pages.py folder README.md ...
import re, sys, pathlib
c = ""
out = pathlib.Path(sys.argv[1])
for page in sys.argv[2:]:
    text = pathlib.Path(page).read_text(encoding="utf-8")
    for m in re.finditer(r"^```lakerek\n(.*?)^```", text, re.S | re.M):
        line = text[:m.start()].count("\n") + 1
        (out / f"{pathlib.Path(page).stem}_line_{line}.lak").write_text(m.group(1), encoding="utf-8", newline="\n")
    c += "".join(m.group(1) for m in re.finditer(r"^```c\n(.*?)^```", text, re.S | re.M))
(out / "fast.c").write_text(c, encoding="utf-8", newline="\n")
