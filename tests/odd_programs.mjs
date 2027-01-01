// Speed may never change an answer. This makes odd programs full of number work, builds each one the quick way, without the whole-number part
// (LAKEREK_DECIMALS) and without anything quick (LAKEREK_PLAIN), and looks whether they print the same, stop with the same mistake and give the
// same exit code. When two don't, it makes the program smaller by itself until only a few lines are left, and shows them.
//
//   node tests/odd_programs.mjs                     20 programs
//   node tests/odd_programs.mjs 300 --seed 5000     300 programs, from number 5000 on. The same number always gives the same program
//   --exe path/to/lakerek.exe    another Lakerek      --at-once 3    how many builds at once
//   --show                       only print the programs      --keep folder    where the programs go
//   --shrink 3                   how many wrong ones to make small (the rest is only listed)
//   --only lanes,grids           only these parts: fn pure self main long table grids lanes grower words books orders rings trees walks
//   --old path/to/lakerek.exe    an older Lakerek too, the plain way: finds words that changed in every way at once
import { spawn } from "node:child_process";
import { mkdirSync, writeFileSync, rmSync, existsSync, mkdtempSync } from "node:fs";
import { join, dirname, resolve } from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";

const argv = process.argv.slice(2);
const opt = (n, d) => { const k = argv.indexOf("--" + n); return k < 0 ? d : argv.splice(k, 2)[1]; };
const flag = n => { const k = argv.indexOf("--" + n); if (k >= 0) argv.splice(k, 1); return k >= 0; };
const SHOW = flag("show");
const EXT = process.platform === "win32" ? ".exe" : "";
const EXE = resolve(opt("exe", process.env.LAKEREK || join(dirname(fileURLToPath(import.meta.url)), "..", "lakerek" + EXT)));
const AT_ONCE = +opt("at-once", 3), FIRST = +opt("seed", 1), SHRINK = +opt("shrink", 3);
const KEEP = opt("keep", null), OLD = opt("old", null), ONLY = opt("only", "").split(",").filter(x => x);
const HOW_MANY = +(argv[0] || 20);

// ---- chance, the same every time for one number ----
function dice(seed) {
  let a = (seed * 2654435761) >>> 0;
  const r = () => { a = (a + 0x6D2B79F5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
  const d = { r, int: (a, b) => a + Math.floor(r() * (b - a + 1)), pick: l => l[Math.floor(r() * l.length)], hit: p => r() < p };
  d.one = (...w) => { let t = 0; for (let i = 0; i < w.length; i += 2) t += w[i]; let x = r() * t; for (let i = 0; i < w.length; i += 2) { x -= w[i]; if (x < 0) return w[i + 1](); } return w[w.length - 1](); };
  return d;
}

// ---- a piece of a line: k is what it gives (n number, b yes or no, t text), p its parts ----
const ex = (k, ...p) => ({ k, p });
const lit = v => ex("n", v < 0 ? `(${v})` : String(v));
const say = e => typeof e === "string" ? e : e.p.map(say).join("");
const line = (...h) => ({ h });
const block = (h, b, z, e = []) => ({ h, b, z, e }); // its first line, what's in it, its last line, and the else parts
function write(list, deep = 0, out = []) {
  const ind = "  ".repeat(deep);
  for (const s of list) {
    out.push(ind + s.h.map(say).join(""));
    if (!s.b) continue;
    write(s.b, deep + 1, out);
    for (const e of s.e) { out.push(ind + e.h.map(say).join("")); write(e.b, deep + 1, out); }
    out.push(ind + s.z);
  }
  return out;
}

const SMALL = [0, 1, 1, 2, 2, 3, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 16, 17, 25, 31, 64, 97, 100, -1, -2, -3, -7, -10, 255, 1000, 1009];
const DECIMAL = [0.1, 0.2, 0.25, 0.3, 0.5, 0.5, 0.75, 1.1, 1.5, 2.5, 2.75, 3.14159, 0.001, 9.99, -0.5, -1.5, -2.25, 1000.125];
const BIG = ["2147483647", "2147483648", "2147483649", "4294967295", "4294967296", "4294967297", "1000000007", "94906265", "94906267", "3037000499", "3037000500", "1125899906842624", "4503599627370495", "4503599627370496", "4503599627370497",
  "9007199254740990", "9007199254740991", "9007199254740992", "9007199254740993", "9007199254740994", "999999999999999", "1000000000000000", "1000000000000001", "9223372036854775807", "9223372036854775808", "18446744073709551616", "1e18", "1e21", "1e300",
  "-2147483648", "-2147483649", "-9007199254740991", "-9007199254740992", "-9007199254740993", "-4503599627370496", "-9223372036854775808", "-1e18"].map(x => x[0] === "-" ? `(${x})` : x);

// what a number is cut off at. Times itself, some of these stay just below 2^53 or 2^63, and some get just past it
const EDGE = [7, 10, 97, 1000, 1009, 65536, 65537, 1000003, 94906265, 94906266, 94906267, 134217728, 1000000007, 2147483648, 3037000499, 3037000500, 3037000501, 4294967296, 4503599627370496, 9007199254740991, 9007199254740993];

function make(seed) {
  const d = dice(seed);
  const tame = d.hit(0.55); // nearly everything in it stays whole and not too big
  let uniq = 0;
  const name = p => p + (++uniq).toString(36);
  const funs = []; // { name, params: [kind], gives, cost, pure }
  const safe = d.hit(0.6); // mistakes are caught with try, or end the program
  const top = [], defs = [];
  const shared = [
    { n: "g_a", k: "n", w: true, set: true }, { n: "g_b", k: "n", w: tame, set: true }, { n: "g_c", k: "n", w: true, set: true },
    { n: "g_l", k: "l", w: true, len: 8, set: true }, { n: "g_m", k: "l", w: tame, len: 6, set: true },
  ];
  top.push(line("g_a = ", lit(d.pick(SMALL))), line("g_b = ", lit(d.pick(tame ? SMALL : DECIMAL))), line("g_c = ", d.hit(tame ? 0.05 : 0.3) ? ex("n", d.pick(BIG)) : lit(d.pick(SMALL))));
  top.push(line("g_l = ", ex("l", "[", Array.from({ length: 8 }, () => d.int(-9, 40)).join(", "), "]")), line("g_m = ", ex("l", "[", Array.from({ length: 6 }, () => d.pick(tame ? SMALL : DECIMAL)).join(", "), "]")));
  const pots = d.hit(0.35);
  if (pots) { defs.push(line("thing pot has a, b")); }

  // what can be used here
  const of = (c, k, w) => c.vars.filter(v => v.k === k && (!w || v.w));
  const inside = (c, more = {}) => ({ ...c, vars: [...c.vars], ...more });
  const nonzero = () => lit(d.pick([1, 2, 2, 3, 3, 4, 5, 7, 8, 10, 11, 16, 97, 100, 1000, -2, -3, -7]));

  function place(c, l) { // a place in a list
    const n = l.len;
    const loops = c.vars.filter(v => v.k === "n" && v.top !== undefined);
    return d.one(
      5, () => { const v = loops.length ? d.pick(loops) : null; return v && v.top < n && v.low >= 0 ? ex("n", v.n) : ex("n", "abs(", whole(c, 1), ") % ", lit(n)); },
      3, () => { const v = loops.length ? d.pick(loops) : null; return v && v.low >= 0 ? ex("n", "(", v.n, " + ", lit(d.int(0, 5)), ") % ", d.hit(0.5) ? lit(n) : ex("n", `length(${l.n})`)) : lit(d.int(0, n - 1)); },
      3, () => ex("n", "abs(", whole(c, 2), ") % ", lit(n)),
      2, () => lit(d.int(0, n - 1)),
      0.6, () => ex("n", `length(${l.n}) - `, lit(d.int(1, 2))),
      c.risky ? 0.5 : 0.04, () => whole(c, 1),
      c.risky ? 0.2 : 0.02, () => num(c, 1),
    );
  }
  function whole(c, deep) { // a number that's meant to be whole
    const v = of(c, "n", true);
    if (deep <= 0) return v.length && d.hit(0.7) ? ex("n", d.pick(v).n) : d.hit(c.big) ? ex("n", d.pick(BIG)) : lit(d.pick(SMALL));
    const a = () => whole(c, deep - 1);
    const lists = of(c, "l", true);
    return d.one(
      4, a,
      tame ? 8 : 1, () => ex("n", "(", a(), " % ", lit(d.pick(EDGE)), ")"),
      tame ? 2 : 0.3, () => ex("n", "(", a(), " % ", lit(d.pick(EDGE)), ") * (", a(), " % ", lit(d.pick(EDGE)), ")"),
      5, () => ex("n", "(", a(), " + ", a(), ")"),
      4, () => ex("n", "(", a(), " - ", a(), ")"),
      3, () => ex("n", "(", a(), " * ", a(), ")"),
      2, () => ex("n", "(", a(), " * ", lit(d.pick(SMALL)), ")"),
      4, () => ex("n", "(", a(), " % ", nonzero(), ")"),
      c.risky ? 0.5 : 0.1, () => ex("n", "(", a(), " % ", a(), ")"),
      3, () => ex("n", "floor(", a(), " / ", nonzero(), ")"),
      0.7, () => ex("n", "round(", a(), " / ", nonzero(), ")"),
      0.4, () => ex("n", "ceiling(", a(), " / ", nonzero(), ")"),
      0.3, () => ex("n", "floor(", num(c, deep - 1), ")"),
      1, () => ex("n", "abs(", a(), ")"),
      1, () => ex("n", d.pick(["min(", "max("]), a(), ", ", a(), ")"),
      0.3, () => ex("n", "clamp(", a(), ", ", lit(d.int(-9, 3)), ", ", lit(d.int(4, 90)), ")"),
      0.3, () => ex("n", "power(", a(), ", ", lit(d.int(tame ? 0 : -1, 3)), ")"),
      0.3, () => ex("n", "floor(sqrt(abs(", a(), ")))"),
      0.3, () => ex("n", "sign(", a(), ")"),
      lists.length ? 3 : 0, () => { const l = d.pick(lists); return ex("n", l.n, "[", place(c, l), "]"); },
      lists.length ? 0.4 : 0, () => ex("n", d.pick(["length(", "sum("]), d.pick(lists).n, ")"),
      0.9, () => call(c, deep - 1) || a(),
      0.2, () => ex("n", "length(\"{", a(), "}\")"),
      0.2, () => ex("n", "number(text(", a(), "))"),
    );
  }
  function num(c, deep) { // any number
    const v = of(c, "n");
    if (deep <= 0) return v.length && d.hit(0.7) ? ex("n", d.pick(v).n) : d.hit(c.big) ? ex("n", d.pick(BIG)) : lit(d.pick(d.hit(0.5) ? SMALL : DECIMAL));
    const a = () => num(c, deep - 1);
    const lists = of(c, "l"), things = of(c, "p");
    return d.one(
      5, () => whole(c, deep),
      4, () => ex("n", "(", a(), " + ", a(), ")"),
      3, () => ex("n", "(", a(), " - ", a(), ")"),
      3, () => ex("n", "(", a(), " * ", a(), ")"),
      3, () => ex("n", "(", a(), " / ", nonzero(), ")"),
      c.risky ? 0.6 : 0.1, () => ex("n", "(", a(), " / ", a(), ")"),
      1, () => ex("n", "(", a(), " % ", d.hit(0.5) ? nonzero() : lit(d.pick([0.5, 2.5, 0.1, -1.5])), ")"),
      1, () => ex("n", "round(", a(), ", ", lit(d.int(0, 4)), ")"),
      1, () => ex("n", d.pick(["round(", "floor(", "ceiling(", "abs("]), a(), ")"),
      0.5, () => ex("n", "sqrt(", a(), ")"),
      0.3, () => ex("n", d.pick(["sin(", "cos("]), a(), ")"),
      0.7, () => ex("n", d.pick(["min(", "max("]), a(), ", ", a(), ")"),
      lists.length ? 2 : 0, () => { const l = d.pick(lists); return ex("n", l.n, "[", place(c, l), "]"); },
      lists.length ? 0.4 : 0, () => ex("n", d.pick(["sum(", "average(", "biggest(", "smallest("]), d.pick(lists).n, ")"),
      things.length ? 3 : 0, () => ex("n", d.pick(things).n, d.pick([".a", ".b"])),
      0.7, () => call(c, deep - 1) || a(),
    );
  }
  const any = (c, deep) => d.hit(c.whole) ? whole(c, deep) : num(c, deep);
  function yes(c, deep) { // a check
    const b = of(c, "b");
    return d.one(
      6, () => ex("b", any(c, deep), d.pick([" < ", " > ", " <= ", " >= ", " = ", " != "]), any(c, deep - 1)),
      3, () => ex("b", whole(c, deep), " % ", lit(d.pick([2, 2, 3, 4, 5, 7])), d.pick([" = ", " != ", " > "]), lit(d.pick([0, 0, 1, 2]))),
      deep > 0 ? 2 : 0, () => ex("b", "(", yes(c, deep - 1), d.pick([" and ", " or "]), yes(c, deep - 1), ")"),
      deep > 0 ? 0.5 : 0, () => ex("b", "not (", yes(c, deep - 1), ")"),
      b.length ? 2 : 0, () => ex("b", d.pick(b).n),
      0.5, () => ex("b", any(c, 0), " between ", lit(d.int(-5, 5)), " and ", lit(d.int(6, 60))),
    );
  }
  function call(c, deep) { // one of the functions made before this one
    const can = funs.filter(f => f.cost * c.times < 6000 && (!c.pure || f.pure) && f.params.every(k => k === "n" || k === "w" || of(c, k === "lw" ? "l" : k, k === "lw").length));
    if (!can.length) return null;
    const f = d.pick(can);
    c.spent.cost += f.cost * c.times;
    if (!f.pure) c.spent.pure = false;
    const args = f.params.flatMap((k, i) => [i ? ", " : "", k === "n" ? any(c, deep) : k === "w" ? (f.small ? ex("n", "abs(", whole(c, 0), ") % ", lit(f.small)) : whole(c, deep)) : d.pick(of(c, k === "lw" ? "l" : k, k === "lw")).n]);
    return ex("n", f.name, "(", ...args, ")");
  }
  function texty(c) { // some text made from numbers
    const t = of(c, "t");
    return d.one(
      3, () => ex("t", "\"<{", any(c, 1), "}>\""),
      1, () => ex("t", "\"{", any(c, 0), ":.2f} {", any(c, 0), "}\""),
      2, () => ex("t", "\"v\" + ", any(c, 0)),
      1, () => ex("t", "text(", any(c, 1), ")"),
      t.length ? 2 : 0, () => ex("t", d.pick(t).n, " + ", any(c, 0), " + \",\""),
    );
  }

  const print = c => {
    const p = [];
    const n = d.int(1, 3);
    for (let i = 0; i < n; i++) {
      const v = c.vars.filter(v => !(v.k === "l" && v.len > 60));
      if (p.length) p.push(", ");
      p.push(v.length && d.hit(0.6) ? ex("x", d.pick(v).n) : d.hit(0.1) ? texty(c) : d.hit(0.1) ? yes(c, 1) : any(c, 2));
    }
    c.spent.pure = false;
    return line("print(", ...p, ")");
  };
  const fresh = (c, k, more) => { const v = { n: c.pre + name("") + "x", k, set: true, ...more }; c.vars.push(v); return v; };
  const settable = (c, k) => c.vars.filter(v => v.k === k && v.set && !(c.pure && v.n.startsWith("g_")));
  const note = (c, v) => { if (v.n.startsWith("g_")) c.spent.pure = false; };

  function change(c) { // gives a number another value
    const can = settable(c, "n");
    if (!can.length) return begin(c);
    const v = d.pick(can);
    note(c, v);
    const e = v.w && !d.hit(c.slip) ? () => whole(c, d.int(1, 2)) : () => any(c, d.int(1, 2));
    return d.one(
      4, () => line(v.n, d.pick([" += ", " += ", " -= "]), e()),
      tame ? 5 : 1, () => line(v.n, " = ", ex("n", "(", ex("n", v.n), d.pick([" * ", " + ", " - "]), e(), ") % ", lit(d.pick(EDGE)))),
      tame ? 2 : 0, () => line(v.n, d.pick([" += ", " -= "]), lit(d.pick(SMALL))),
      tame ? 0.4 : 0, () => line(v.n, " = ", ex("n", d.pick(BIG.slice(11, 24)))),
      tame ? 0.3 : 1, () => line(v.n, " *= ", d.hit(0.7) ? lit(d.pick([2, 3, 7, -1, -2, 10, 1000])) : e()),
      0.4, () => line(v.n, " /= ", nonzero()),
      3, () => line(v.n, " = ", e()),
      3, () => line(v.n, " = (", ex("n", v.n), d.pick([" * ", " + ", " - "]), e(), ") % ", lit(d.pick([7, 97, 1000, 1009, 10007, 65536, 1000000007]))),
      1, () => line(v.n, " = if ", yes(c, 1), " then ", e(), " else ", e()),
      0.5, () => line(v.n, " = floor(", ex("n", v.n), " / ", lit(d.pick([2, 3, 10])), ")"),
    );
  }
  function begin(c) { // a new variable
    return d.one(
      6, () => { const w = d.hit(c.whole); const e = w ? whole(c, d.int(0, 2)) : num(c, d.int(0, 2)); return line(fresh(c, "n", { w }).n, " = ", e); },
      0.8, () => { const e = yes(c, 1); return line(fresh(c, "b").n, " = ", e); },
      0.6, () => { const e = texty(c); return line(fresh(c, "t").n, " = ", e); },
      1.2, () => { const w = d.hit(0.6), len = d.pick([1, 3, 5, 8, 10, 16]); return line(fresh(c, "l", { w, len }).n, " = fill(", lit(len), ", ", w || d.hit(0.5) ? lit(d.pick(SMALL)) : lit(d.pick(DECIMAL)), ")"); },
      1, () => { const w = d.hit(0.6), len = d.int(1, 5); const e = Array.from({ length: len }, (_, i) => [i ? ", " : "", w ? whole(c, 1) : num(c, 1)]).flat(); return line(fresh(c, "l", { w, len }).n, " = [", ...e, "]"); },
      of(c, "l").length ? 0.7 : 0, () => { const l = d.pick(of(c, "l")); return line(fresh(c, "l", { w: l.w, len: l.len, set: l.set }).n, " = ", d.hit(0.7) ? l.n : ex("l", "copy(", l.n, ")")); },
      pots ? 1 : 0, () => { const e = ["pot(", any(c, 1), ", ", any(c, 1), ")"]; return line(fresh(c, "p").n, " = ", ...e); },
      pots && of(c, "p").length ? 0.3 : 0, () => { const p = d.pick(of(c, "p")); return line(fresh(c, "p").n, " = ", p.n); },
    );
  }
  function listy(c) { // changes a list
    const can = settable(c, "l");
    if (!can.length) return begin(c);
    const l = d.pick(can);
    note(c, l);
    const e = l.w && !d.hit(c.slip) ? whole(c, 2) : any(c, 2);
    return d.one(
      5, () => line(l.n, "[", place(c, l), "] = ", e),
      4, () => line(l.n, "[", place(c, l), "] ", d.pick(["+=", "+=", "-=", "*="]), " ", e),
      c.times < 200 && !c.going ? 1 : 0, () => line("add ", e, " to ", l.n),
    );
  }
  function iffy(c, deep) {
    const head = yes(c, 1);
    if (d.hit(0.3)) { const s = d.hit(0.3) && c.fn ? line("return ", any(c, 1)) : d.hit(0.15) && c.skip ? line("skip") : d.hit(0.15) && c.loop ? line("loopend") : d.hit(0.5) ? change(inside(c)) : listy(inside(c)); return line("if ", head, ", ", ...s.h); }
    const e = [];
    if (d.hit(0.25)) e.push({ h: ["else if ", yes(c, 1)], b: body(inside(c), d.int(1, 2), deep - 1) });
    if (d.hit(0.5)) e.push({ h: ["else"], b: body(inside(c), d.int(1, 2), deep - 1) });
    return block(["if ", head], body(inside(c), d.int(1, 3), deep - 1), "end if", e);
  }
  function loopy(c, deep) {
    const most = Math.min(60, Math.floor(900 / c.times));
    const n = d.int(0, Math.max(2, Math.min(most, d.pick([3, 5, 9, 20, 60]))));
    const rest = c.vars.filter(v => v.n !== "count" && v.n !== "item");
    const around = (more, vars = []) => ({ ...c, vars: [...rest, ...vars], times: c.times * Math.max(1, n), loop: true, skip: true, ...more });
    const size = d.int(1, 4);
    const lists = of(c, "l").filter(l => l.len * c.times < 3000);
    return d.one(
      4, () => block(["loop ", d.hit(0.8) ? lit(n) : ex("n", "abs(", whole(c, 1), ") % ", lit(n + 1))], body(around({}, [{ n: "count", k: "n", w: true, low: 0, top: n - 1 }]), size, deep - 1), "end loop"),
      4, () => { const low = d.pick([0, 0, 0, 1, 2, -3, -10, 5]), i = name("i_"), by = d.pick([0, 0, 0, 2, 3, 7]), hi = low + n * Math.max(1, by); return block([`loop ${i} from `, d.hit(0.8) ? lit(low) : ex("n", "min(abs(", whole(c, 0), "), ", lit(low + 9), ")"), " to ", d.hit(0.8) ? lit(hi) : ex("n", "min(", whole(c, 1), ", ", lit(hi), ")"), by ? ` by ${by}` : ""], body(around({ times: c.times * Math.max(1, n + 10) }, [{ n: i, k: "n", w: true, low, top: hi }]), size, deep - 1), "end loop"); },
      1.5, () => { const low = d.pick([0, 0, 1, -4]), i = name("i_"), by = d.pick([0, 0, 1, 2, 5]), hi = low + n * Math.max(1, by); return block([`loop ${i} from `, lit(hi), " down to ", lit(low), by ? ` by ${by}` : ""], body(around({}, [{ n: i, k: "n", w: true, low, top: hi }]), size, deep - 1), "end loop"); },
      0.5, () => { const i = name("i_"), by = d.pick([0.1, 0.25, 0.5, 1.5]); return block([`loop ${i} from `, lit(d.pick([0, 1, -1, 0.5])), " to ", lit(Math.ceil(n * by) + 1), ` by ${by}`], body(around({}, [{ n: i, k: "n", w: false }]), size, deep - 1), "end loop"); },
      2.5, () => { // counts by itself
        const v = name(c.pre) + "k", low = d.pick([0, 0, 1, 1, 2, 10, -5]), by = d.pick([1, 1, 1, 2, 3, 0.5]), hi = low + n * by, w = by >= 1;
        const first = d.hit(0.3), step = line(v, d.pick([" += ", ` = ${v} + `]), lit(by));
        const at = around({ skip: first }, [{ n: v, k: "n", w, low: first ? undefined : low, top: first ? undefined : hi }]);
        const b = body(at, size, deep - 1);
        first ? b.unshift(step) : b.push(step);
        const how = d.int(0, 3);
        const head = how === 0 ? ["loop while ", ex("b", v, d.pick([" < ", " <= "]), lit(hi))] : how === 1 ? ["loop until ", ex("b", v, " >= ", lit(hi))] : ["loop"];
        if (how > 1) b.splice(how === 2 ? 0 : d.int(0, b.length), 0, line("loopend if ", ex("b", v, d.pick([" >= ", " > "]), lit(hi))));
        return [line(v, " = ", lit(low)), block(head, b, "end loop"), line("print(\"k\", ", v, ")")];
      },
      1, () => { // halves, a collatz, or digits backwards
        const v = name(c.pre) + "h", s = name(c.pre) + "s", kind = d.int(0, 2);
        const from = ex("n", "abs(", whole(c, 1), ") % ", lit(d.pick([1000, 100000, 1000000007])));
        const at = around({ times: c.times * 40, skip: false }, [{ n: v, k: "n", w: true }, { n: s, k: "n", w: true }]);
        const more = d.hit(0.5) ? body(at, 1, 0) : [];
        const round = kind === 0 ? [line(v, " = floor(", v, " / ", lit(d.pick([2, 3, 10])), ")")] : kind === 1 ? [line(v, " = if ", ex("b", v, " % 2 = 0"), " then ", ex("n", v, " / 2"), " else ", ex("n", "3 * ", v, " + 1"))] : [line(s, " = ", ex("n", s, " * 10 + ", v, " % 10")), line(v, " = floor(", v, " / 10)")];
        return [line(v, " = ", from), line(s, " = 0"), block(["loop while ", ex("b", v, kind === 1 ? " > 1 and " : " > 0 and ", s, kind === 2 ? " < 1e17" : " < 40")], [...round, ...(kind === 2 ? [] : [line(s, " += 1")]), ...more], "end loop"), line("print(", v, ", ", s, ")")];
      },
      lists.length ? 2 : 0, () => { const l = d.pick(lists); const i = d.hit(0.5) ? name("v_") : "item"; return block(i === "item" ? [`loop `, l.n] : [`loop ${i} in `, l.n], body(around({ times: c.times * l.len, going: true }, [{ n: i, k: "n", w: l.w }, { n: "count", k: "n", w: true, low: 0, top: l.len - 1 }]), size, deep - 1), "end loop"); },
    );
  }
  function body(c, n, deep) {
    const out = [];
    for (let i = 0; i < n; i++) {
      c.spent.cost += c.times;
      const s = d.one(
        3, () => begin(c),
        5, () => change(c),
        3, () => listy(c),
        deep > 0 ? 2.5 : 0, () => iffy(c, deep),
        deep > 0 && c.times < 400 && !c.pure ? 3 : 0, () => loopy(c, deep),
        deep > 0 && c.times < 30 && c.pure ? 1.5 : 0, () => loopy(c, deep),
        !c.pure && c.times < 120 ? 1.5 : 0, () => print(c),
        c.skip ? 0.3 : 0, () => line("skip if ", yes(c, 1)),
        c.loop && !c.pure ? 0.3 : 0, () => line("loopend if ", yes(c, 1)),
        c.fn ? 0.3 : 0, () => line("if ", yes(c, 1), ", return ", any(c, 1)),
        of(c, "p").length ? 1 : 0, () => { const p = d.pick(of(c, "p")); c.spent.pure = false; return line(p.n, d.pick([".a", ".b"]), d.pick([" = ", " += ", " *= "]), any(c, 1)); },
        settable(c, "n").length > 1 ? 0.3 : 0, () => { const v = settable(c, "n"), a = d.pick(v), b = d.pick(v); if (a.n === b.n) return change(c); note(c, a); note(c, b); return line("swap ", a.n, ", ", b.n); },
        settable(c, "t").length ? 1 : 0, () => { const t = d.pick(settable(c, "t")); return line(t.n, c.times > 100 ? " = " : " += ", texty(c)); },
      );
      out.push(...[s].flat());
    }
    return out;
  }
  // a loop that Lakerek may share over every core: many rounds, or only a few
  function long(c) {
    const n = d.pick([2, 3, 7, 10, 33, 100, 4095, 4096, 4097, 5000, 9000, 20000, 33333]), out = [], b = [], after = [];
    const by = name(c.pre) + "r", self = d.hit(0.25), at = self ? by : "count";
    const rest = c.vars.filter(v => v.n !== "count" && v.n !== "item");
    const r = { ...c, vars: [...rest.filter(v => v.k !== "p").map(v => ({ ...v, set: false })), { n: at, k: "n", w: true }], times: Math.max(5, n / 20), pure: d.hit(0.9), fn: false, loop: false, skip: false, big: c.big / 4 };
    const x = name(c.pre) + "x";
    b.push(line(x, " = ", d.hit(0.4) ? ex("n", "(", at, " * ", lit(d.pick([1, 3, 31, 7919, 1000003])), " + ", any(r, 0), ") % ", lit(d.pick(EDGE))) : any(r, 2)));
    r.vars.push({ n: x, k: "n", w: true, set: false });
    const parts = d.int(1, 3);
    for (let i = 0; i < parts; i++) d.one(
      4, () => { const t = name(c.pre) + "t"; out.push(line(t, " = ", d.hit(0.35) ? ex("n", d.pick(BIG)) : lit(d.pick(d.hit(0.8) ? SMALL : DECIMAL)))); const add = [line(t, d.pick([" += ", " += ", " -= "]), whole(r, 1))]; b.push(d.hit(0.5) ? add[0] : d.hit(0.5) ? line("if ", yes(r, 1), ", ", ...add[0].h) : block(["if ", yes(r, 1)], add, "end if")); after.push(t); },
      1, () => { const t = name(c.pre) + "t"; out.push(line(t, " = 0")); b.push(line(t, " += ", num(r, 1))); after.push(t); },
      0.7, () => { const t = name(c.pre) + "o"; out.push(line(t, " = ", d.hit(0.5) ? ex("n", d.pick(BIG.slice(11, 24))) : lit(0))); b.push(line(t, d.pick([" += ", " -= "]), lit(d.int(1, 16)))); after.push(t); },
      3, () => { const t = name(c.pre) + "b", who = name(c.pre) + "w"; out.push(line(t, " = ", lit(d.pick([0, 0, -1, 1000, -1000, 0.5]))), line(who, " = -1")); const e = d.hit(0.7) ? ex("n", x) : whole(r, 1); b.push(block(["if ", ex("b", e, d.pick([" > ", " < ", " >= ", " <= "]), t)], [line(t, " = ", d.hit(0.85) ? e : ex("n", x)), ...(d.hit(0.8) ? [line(who, " = ", at)] : [])], "end if")); after.push(t, who); },
      1.5, () => { const l = name(c.pre) + "l"; out.push(line(l, " = []")); const a = line("add ", any(r, 1), " to ", l); b.push(d.hit(0.5) ? a : block(["if ", yes(r, 1)], [a], "end if")); after.push(ex("n", "length(", l, ")"), ex("n", "sum(", l, ")")); },
      1, () => { const t = name(c.pre) + "y"; out.push(line(t, " = ", lit(d.pick(SMALL)))); b.push(block(["if ", yes(r, 1)], [line(t, " = ", any(r, 1))], "end if")); after.push(t); },
      0.5, () => { const t = name(c.pre) + "s"; out.push(line(t, " = 0")); b.push(line(t, " = (", t, " * 31 + ", whole(r, 1), ") % 1000003")); after.push(t); },
      0.7, () => { const j = name(c.pre) + "j"; out.push(line(j, " = 0")); b.push(block(["loop 5"], [line(j, " += ", whole({ ...r, vars: [...r.vars.filter(v => v.n !== "count"), { n: "count", k: "n", w: true }] }, 1))], "end loop")); after.push(j); },
      0.3, () => { b.push(...body({ ...r, fn: false }, 1, 1)); },
    );
    if (self) { const s = d.pick([1, 1, 2, 3]); b.push(line(by, " += ", lit(s))); out.push(line(by, " = ", lit(d.pick([0, 1, 1, 2, 10])))); out.push(d.hit(0.5) ? block(["loop while ", ex("b", by, d.pick([" < ", " <= "]), lit(n * s))], b, "end loop") : block(["loop"], [line("loopend if ", ex("b", by, d.pick([" >= ", " > "]), lit(n * s))), ...b], "end loop")); after.push(by); }
    else out.push(block(["loop ", lit(n)], b, "end loop"));
    if (d.hit(0.3)) after.push(x);
    out.push(line("print(\"long\"", ...after.flatMap(a => [", ", a]), ")"));
    c.spent.cost += n; c.spent.pure = false;
    return out;
  }

  // fills a table. Rounds that each have places of their own can go on every core, and the others can't
  function table(c) {
    const wide = d.pick([1, 5, 16, 50, 120]), tall = d.pick([3, 20, 90, 150, 400]), n = wide * tall, out = [], t = name(c.pre) + "q", from = name(c.pre) + "z", x = name("x_"), y = name("y_");
    const two = d.hit(0.6), w = d.hit(0.6);
    out.push(line(t, " = fill(", lit(n), ", ", lit(d.pick(SMALL)), ")"), line(from, " = fill(", lit(n), ", ", lit(d.pick(w ? SMALL : DECIMAL)), ")"));
    if (d.hit(0.15)) out.push(line(from, " = ", t)); // two names for one list
    out.push(block(["loop ", lit(n)], [line(from, "[count] = ", ex("n", "(count * ", lit(d.pick([7, 31, 7919])), ") % ", lit(d.pick([10, 97, 1009])), w ? "" : " / 8"))], "end loop"));
    const size = d.hit(0.3), side = size ? [name(c.pre) + "w", name(c.pre) + "h"] : [lit(wide), lit(tall)];
    if (size) out.push(line(side[0], " = ", lit(wide)), line(side[1], " = ", lit(tall)));
    const own = d.hit(0.75);
    const spot = () => two ? d.one(
      own ? 12 : 3, () => ex("n", `${y} * `, side[0], ` + ${x}`),
      1, () => ex("n", `${x} * `, side[1], ` + ${y}`),
      1, () => ex("n", `${y} * `, side[0], ` + `, side[0], ` - 1 - ${x}`),
      own ? 0.3 : 2, () => ex("n", `(${y} * `, side[0], ` + ${x} + `, lit(d.int(1, 9)), `) % `, lit(n)),
      own ? 0 : 2, () => ex("n", `${y} + ${x}`), own ? 0.2 : 1, () => ex("n", x), own ? 0.1 : 1, () => ex("n", y),
      c.risky ? 1 : 0.1, () => ex("n", `${y} * `, side[0], ` + ${x} + `, lit(d.int(1, 3))),
    ) : d.one(
      own ? 12 : 3, () => ex("n", "count"),
      1, () => ex("n", lit(n - 1), " - count"), 1, () => ex("n", "(count * ", lit(d.pick([2, 3, 7])), ") % ", lit(n)),
      own ? 0 : 2, () => ex("n", "floor(count / ", lit(d.int(2, 4)), ")"), own ? 0 : 1, () => ex("n", "count % ", lit(d.pick([2, 7, 10]))),
      own ? 0 : 1, () => ex("n", "abs(", whole(c, 1), ") % ", lit(n)),
      c.risky ? 1 : 0.1, () => ex("n", "count + ", lit(d.int(1, 3))),
    );
    const vars = [...c.vars.filter(v => v.k === "n" && v.n !== "count").map(v => ({ ...v, set: false })), ...(two ? [{ n: x, k: "n", w: true }, { n: y, k: "n", w: true }] : [{ n: "count", k: "n", w: true }])];
    const r = { ...c, vars, times: n, pure: true, fn: false, loop: false, skip: false, big: c.big / 4 };
    const mine = spot(), b = [], other = () => d.hit(0.15) ? t : from;
    if (d.hit(0.4)) { const s = name(c.pre) + "u", k = name("k_"); b.push(line(s, " = 0"), block([`loop ${k} from 0 to `, lit(d.int(0, 9))], [line(s, " += ", other(), "[", ex("n", two ? `(${y} * ` : "(count * ", lit(d.pick([1, 3, wide])), ` + ${k}) % `, lit(n)), "] * ", d.hit(0.5) ? k : any(r, 0))], "end loop")); r.vars.push({ n: s, k: "n", w }); }
    const value = d.one(3, () => any(r, 2), 3, () => ex("n", other(), "[", spot(), "] + ", any(r, 1)), 1, () => ex("n", t, "[", mine, "] * 2 + ", any(r, 0)));
    const put = line(t, "[", mine, "]", d.hit(0.75) ? " = " : " += ", value);
    b.push(d.hit(0.7) ? put : block(["if ", yes(r, 1)], [put], "end if", d.hit(0.4) ? [{ h: ["else"], b: [line(t, "[", d.hit(0.7) ? mine : spot(), "] = ", any(r, 0))] }] : []));
    if (d.hit(0.15)) b.push(line(d.hit(0.5) ? t : from, "[", spot(), "] = ", any(r, 1)));
    if (d.hit(0.1)) b.push(line("if ", yes(r, 1), ", ", d.pick(["skip", "loopend"])));
    const go = two ? block([`loop ${y} from 0 to `, side[1], " - 1"], [block([`loop ${x} from 0 to `, side[0], " - 1"], b, "end loop")], "end loop") : block(["loop ", lit(n)], b, "end loop");
    const after = [line("sum_up = 7"), block([`loop v_ in ${t}`], [line("sum_up = (sum_up * 31 + v_) % 1000003")], "end loop"), line(`print("table", sum_up, sum(${from}), part(${t}, 0, ${Math.min(n, 9)}))`)];
    // what was written before a mistake has to be there afterwards, and nothing of what comes later
    out.push(...(d.hit(0.5) ? [block(["try"], [go], "end try", [{ h: ["if it fails"], b: [line("print(\"table stopped:\", problem)")] }])] : [go]), ...after);
    c.spent.cost += n * 4; c.spent.pure = false;
    return out;
  }

  // a table times a table, and rows of their own in a list of lists
  function grids(c) {
    const a = name(c.pre) + "a", b = name(c.pre) + "b", o = name(c.pre) + "o", t = name(c.pre) + "t", n = name(c.pre) + "n", y = name("y_"), x = name("x_"), k = name("k_"), size = d.pick([1, 2, 3, 7, 16, 17, 33, 64, 65, 80]), out = [line(n, " = ", lit(size))];
    const fillings = e => ex("n", d.hit(0.5) ? `(count * ${d.pick([7, 31, 101])}) % ${d.pick([5, 13, 1000])}` : d.hit(0.5) ? `count % 7 - 3` : `(count % 11) * ${d.pick(DECIMAL)}`);
    const sq = `${n} * ${n}`, sum = l => [line("sum_up = 3"), block([`loop v_ in ${l}`], [line("sum_up = (sum_up * 31 + v_) % 1000003")], "end loop")];
    if (d.hit(0.6)) {
      out.push(line(a, ` = fill(${sq}, 0)`), line(b, d.hit(0.1) ? ` = ${a}` : ` = fill(${sq}, 0)`), line(o, d.hit(0.1) ? ` = ${d.pick([a, b])}` : ` = fill(${sq}, ${d.pick([0, 1])})`));
      out.push(block([`loop ${sq}`], [line(a, "[count] = ", fillings()), line(b, "[count] = ", fillings())], "end loop"));
      const off = () => d.hit(c.risky ? 0.15 : 0.04) ? d.pick([" + 1", " - 1", ` + ${n}`]) : "";
      const one = ex("n", `${a}[${d.pick([`${y} * ${n} + ${k}`, `${k} + ${y} * ${n}`, `${y} * ${n} + ${k}`, `${k} * ${n} + ${y}`])}${off()}]`), two = ex("n", `${b}[${d.pick([`${k} * ${n} + ${x}`, `${k} * ${n} + ${x}`, `${x} * ${n} + ${k}`])}${off()}]`);
      const inner = [block([`loop ${k} from ${d.hit(0.9) ? 0 : 1} to ${n} - ${d.hit(0.92) ? 1 : d.pick([0, 2])}`], [line(d.hit(0.8) ? t : `${o}[${y} * ${n} + ${x}]`, " += ", one, d.pick([" * ", " * ", " * ", " + ", " - "]), two), ...(d.hit(0.1) ? [change(inside(c))] : [])], "end loop")];
      const all = [line(t, " = ", lit(d.pick([0, 0, 0, 1, 0.5]))), ...inner, line(o, `[${y} * ${n} + ${x}] = ${t}`)];
      const go = block([`loop ${y} from 0 to ${n} - 1`], [block([`loop ${x} from 0 to ${n} - 1`], all, "end loop")], "end loop");
      out.push(...(d.hit(0.4) ? [block(["try"], [go], "end try", [{ h: ["if it fails"], b: [line("print(\"times stopped:\", problem)")] }])] : [go]), ...sum(o), line("print(\"times\", sum_up, ", t, `, part(${o}, 0, ${Math.min(size * size, 6)}))`));
      c.spent.cost += size ** 3;
    } else {
      const wide = Math.min(size, 40), tall = d.int(1, 30), g = o;
      out.push(line(g, " = []"), block([`loop ${tall}`], [line(d.hit(0.9) ? `add fill(${wide}, 0) to ${g}` : `add fill(${wide} + count % 2, 1) to ${g}`)], "end loop"));
      if (d.hit(0.2) && tall > 2) out.push(line(`${g}[1] = ${g}[0]`)); // one row under two names
      const r = { ...c, vars: [...c.vars.filter(v => v.k === "n" && v.n !== "count").map(v => ({ ...v, set: false })), { n: x, k: "n", w: true }, { n: y, k: "n", w: true }], pure: true, times: wide * tall, loop: false, skip: false, fn: false };
      const near = ex("n", `${g}[${d.pick([y, `(${y} + 1) % ${tall}`, `(${y} + ${tall - 1}) % ${tall}`])}][${d.pick([x, `(${x} + 1) % ${wide}`])}]`);
      const put = [line(`${g}[${y}][${x}]`, d.pick([" = ", " = ", " += "]), d.hit(0.5) ? any(r, 2) : ex("n", near, " + ", any(r, 1)))];
      if (d.hit(0.25)) put.unshift(line("one_row = ", `${g}[${y}]`), line(`one_row[${wide - 1}] += 1`));
      const last = `${tall} - ${d.hit(0.93) ? 1 : 0}`;
      const go = block([`loop ${y} from 0 to ${last}`], [block([`loop ${x} from 0 to ${wide} - 1`], put, "end loop")], "end loop");
      out.push(...(d.hit(0.4) ? [block(["try"], [go], "end try", [{ h: ["if it fails"], b: [line("print(\"rows stopped:\", problem)")] }])] : [go]));
      out.push(line("sum_up = 3"), block([`loop row_ in ${g}`], [block(["loop v_ in row_"], [line("sum_up = (sum_up * 31 + v_) % 1000003")], "end loop")], "end loop"), line(`print("rows", sum_up, ${g}[0][0], length(${g}[${tall - 1}]))`));
      c.spent.cost += wide * tall * 4;
    }
    c.spent.pure = false;
    return out;
  }
  // rounds that only work out decimals until they're done, 16 of them at the same time
  function lanes(c) {
    const n = d.pick([1, 16, 17, 32, 33, 34, 48, 49, 50, 51, 64, 65, 100, 200]), x = name(c.pre) + "x", y = name(c.pre) + "y", i = name(c.pre) + "i", t = name(c.pre) + "t", sum = name(c.pre) + "s", l = name(c.pre) + "l", col = name("c_"), out = [line(sum, " = 0"), line(t, " = ", lit(d.pick([0, 77, 0.5]))), line(l, ` = fill(${n}, `, lit(d.pick([0, -1])), ")")];
    const top = d.pick([1, 2, 7, 8, 30, 60]), f = { ...c, vars: [x, y].map(v => ({ n: v, k: "n" })).concat([{ n: col, k: "n", w: true }, { n: i, k: "n", w: true }]), pure: true, times: n * top, big: 0 };
    let was = false; // t is only looked at after it's set in the same round, mostly
    const some = () => d.pick([x, x, y, y, was || d.hit(0.05) ? t : x, lit(d.pick(DECIMAL)), lit(d.int(-3, 3)), i, col]);
    const few = () => d.one(3, () => ex("n", x, d.pick([" * ", " + ", " - "]), y), 3, () => ex("n", x, " * ", x, " - ", y, " * ", y), 2, () => ex("n", "2 * ", x, " * ", y), 2, () => ex("n", some(), " * ", lit(d.pick(DECIMAL))), 1, () => ex("n", x, " / ", lit(d.pick([2, 3, -4]))), 2, () => ex("n", some(), d.pick([" * ", " + ", " - "]), some()), 0.2, () => num(f, 1), 0.5, () => ex("n", d.pick(["abs(", "sqrt(abs(", "floor("]).replace("sqrt(abs(", "abs("), x, ")"), 0.3, () => ex("n", d.pick(["min(", "max("]), x, ", ", y, ")"));
    const put = () => line(d.pick([x, y, t]), d.pick([" = ", " = ", " += ", " -= "]), few());
    const start = [line(x, " = ", ex("n", col, " * ", lit(d.pick([0.1, 3, 0.05, 1])), d.pick([" / ", " * "]), lit(n), " - ", lit(d.pick([2, 0.5, 20])))), line(y, " = ", d.hit(0.7) ? lit(d.pick([0, 1, 0.3, -2])) : ex("n", col, " - ", lit(d.int(0, 40)))), line(i, " = 0")];
    const b = [line(t, " = ", few(), d.pick([" + ", " - "]), d.pick([x, y, "0.25"]))]; was = true; b.push(...(d.hit(0.7) ? [line(y, " = ", few())] : []), line(x, " = ", d.hit(0.7) ? t : few()));
    for (let q = d.int(0, 2); q > 0; q--) b.splice(d.int(1, b.length), 0, d.hit(0.4) ? line("if ", some(), d.pick([" > ", " < ", " = ", " != ", " <= "]), some(), ", ", ...put().h) : d.hit(0.4) ? block([line("if ", x, d.pick([" > ", " < "]), some()).h].flat(), [put(), ...(d.hit(0.4) ? [put()] : [])], "end if", d.hit(0.6) ? [{ h: ["else"], b: [d.hit(0.2) ? line("if ", y, " > ", some(), ", loopend") : put()] }] : []) : d.hit(0.3) ? line("if ", some(), " > ", lit(d.pick([1, 50, 1000])), ", loopend") : d.hit(0.7) ? put() : line(y, " = if ", x, " > ", y, " then ", x, " else ", some()));
    b.splice(d.hit(0.8) ? b.length : d.int(0, b.length), 0, line(i, " += 1"));
    const stop = ex("b", d.pick([`${x} * ${x} + ${y} * ${y} < 4`, `${x} * ${x} + ${y} * ${y} < 4`, `${x} < 100`, `${x} > -50`, `abs(${x}) < 1000`, `${x} != ${y}`, `not (${x} > 5 or ${y} > 5)`]));
    const h = d.hit(0.8) ? ["loop while ", ex("b", i, " < ", lit(top), " and ", stop)] : [`loop ${top}`];
    const body2 = [...start, block(h, b, "end loop"), d.hit(0.6) ? line(l, `[${col}] = `, d.pick([i, `${i} + 0`, x, `${x} + ${i}`, `${t} + ${y}`])) : line(sum, " += ", d.pick([i, i, x, t])), ...(d.hit(0.4) ? [line(`if ${i} = ${top}, ${sum} += 1`)] : [])];
    const o = name("o_");
    const go = block([`loop ${col} from 0 to ${n - 1}`], body2, "end loop");
    out.push(d.hit(0.4) ? block([`loop ${o} from 0 to 4`], [go], "end loop") : go, line("print(\"lanes\", ", (d.hit(0.3) ? [sum, l] : [sum, t, x, y, i, l]).join(", "), ")"));
    c.spent.cost += n * top; c.spent.pure = false;
    return out;
  }
  // places that go around, like (x + 1) % wide, and lists that only get some of their places set
  function rings(c) {
    const q = e => name(c.pre) + e, wide = q("w"), tall = q("h"), from = q("f"), to = q("t"), x = name("x_"), y = name("y_"), by = q("b"), n = q("n"), sum = q("s"), last = q("l");
    const W = d.pick([1, 2, 7, 8, 9, 15, 16, 17, 30, 40, 64, 100, 257]), H = d.pick([1, 2, 3, 8, 20]), B = d.pick([0, 1, 1, 1, 2, 7, 8, 20, W, W - 1, W >> 1]);
    const out = [line(wide, " = ", lit(W)), line(tall, " = ", lit(H)), line(by, " = ", lit(B)), line(sum, " = 0"), line(last, " = ", lit(d.pick([0, -1, 0.5]))), line(from, ` = fill(${wide} * ${tall}, 0)`), block([`loop ${wide} * ${tall}`], [line(from, "[count] = ", d.pick(["count * 7 % 11", "count % 3", "count * 0.5", "count", "count * 31 % 5 - 2"]))], "end loop"), line(to, d.hit(0.12) ? ` = ${from}` : ` = fill(${wide} * ${tall}, ${d.pick([0, 1, -3])})`)];
    const len = d.hit(0.9) ? wide : String(d.pick([8, 9, 16, 37, 128])), off = () => d.pick([by, by, "1", "1", "2", String(d.int(0, 60))]);
    const around = () => { const k = off(); return d.pick([`(${x} + ${k}) % ${len}`, `(${x} + ${k}) % ${len}`, `(${x} + ${len} - ${k}) % ${len}`, `(${x} - ${k} + ${len}) % ${len}`, `(${k} + ${x}) % ${len}`, `(${x} + ${k} + ${y}) % ${len}`, `(${x} * 2 + ${k}) % ${len}`, `(${k} - ${x} + ${len} * 3) % ${len}`]); };
    const inner = [], names = [];
    for (let k = d.int(1, 3); k > 0; k--) { const a = q("a"); names.push(a); inner.push(line(a, " = ", around())); }
    const row = () => d.pick([`${y} * ${wide}`, `${y} * ${wide}`, `(${y} + 1) % ${tall} * ${wide}`, `(${y} + ${tall} - 1) % ${tall} * ${wide}`, "0"]);
    const spot = () => `${row()} + ${d.hit(0.7) ? d.pick(names) : d.hit(0.5) ? x : around()}`, see = () => `${from}[${spot()}]`;
    inner.push(line(n, " = ", Array.from({ length: d.int(1, 4) }, see).join(d.pick([" + ", " + ", " - "]))));
    const when = ex("b", d.pick([`${n} % 3 = 0`, `${n} > 4`, `${n} % 3 = 0 or ${n} > 8 and ${from}[${y} * ${wide} + ${x}] = 1`, `${n} != ${x}`, `${d.pick(names)} > ${x}`, `${n} > 2 and ${x} % 4 != 1`, `not (${n} < 3 or ${x} = 5)`]));
    const put = d.hit(0.75) ? `${y} * ${wide} + ${x}` : spot(), what = d.pick([n, `${n} + ${x}`, `${n} * 0.5`, `${x}`, `${n} % 5`, `if ${n} > 3 then 1 else 0`, `${to}[${y} * ${wide} + ${x}] + 1`]);
    inner.push(d.hit(0.55) ? line("if ", when, `, ${to}[${put}] = ${what}`) : d.hit(0.3) ? block(["if ", when], [line(`${to}[${put}] = ${what}`)], "end if", [{ h: ["else"], b: [line(`${to}[${put}] = ${d.pick([x, n, "7"])}`)] }]) : line(`${to}[${put}] = ${what}`));
    if (d.hit(0.4)) inner.push(line(sum, " += ", d.pick([n, x, `${to}[${y} * ${wide} + ${x}]`])));
    if (d.hit(0.3)) inner.push(line(last, " = ", d.pick([...names, n])));
    if (d.hit(0.15)) inner.push(line(`if ${n} > ${last}, ${last} = ${n}`));
    const go = block([`loop ${y} from 0 to ${tall} - 1`], [block([`loop ${x} from ${d.hit(0.9) ? 0 : 3} to ${wide} - ${d.hit(0.9) ? 1 : d.pick([0, 2])}`], inner, "end loop")], "end loop");
    out.push(...(d.hit(0.15) ? [block(["try"], [go], "end try", [{ h: ["if it fails"], b: [line("print(\"ring stopped:\", problem)")] }])] : [go]));
    out.push(line("sum_up = 3"), block([`loop v_ in ${to}`], [line("sum_up = (sum_up * 31 + v_) % 1000003")], "end loop"), line(`print("ring", sum_up, ${sum}, ${last}, part(${to}, 0, ${Math.min(6, W * H)}))`));
    c.spent.pure = false; c.spent.cost += W * H;
    return out;
  }
  // things with things in them: looked at, changed while they're looked at, and made in loops
  let wood = false;
  function trees(c) {
    if (!wood) {
      wood = true;
      defs.unshift(line("thing knot has left as knot or nothing, right as knot or nothing, worth as number"));
      const gain = d.pick(["w", "w + 1", "w * 2", "w / 2", "deep"]);
      defs.push(block(["function knots deep, w ="], [line(`if deep <= 0, return knot(nothing, nothing, w)`), line(`return knot(knots(deep - 1, w), knots(deep - ${d.pick([1, 1, 2])}, ${gain}), w)`)], "end function"));
      defs.push(block(["function size_of t ="], [line("if t is nothing, return 0"), line(d.pick(["return size_of(t.left) + size_of(t.right) + 1", "return 1 + size_of(t.right) + size_of(t.left)"]))], "end function"));
      defs.push(block(["function worth_of t ="], [line("if t is nothing, return 0"), line(d.pick(["return t.worth + worth_of(t.left) * 2 - worth_of(t.right)", "return t.worth + max(worth_of(t.left), worth_of(t.right))", "return (worth_of(t.left) * 31 + worth_of(t.right) + t.worth) % 1000003"]))], "end function"));
      defs.push(block(["function cut t, which ="], [block(["if which % 2 = 0"], [line("t.left = nothing")], "end if", [{ h: ["else"], b: [line("t.right = t.left")] }]), line("return which")], "end function"));
      defs.push(block(["function after a, b ="], [line(d.pick(["if a is nothing, return b", "if a is not nothing, return size_of(a) + b"])), line("return b - 1")], "end function"));
      defs.push(block(["function worst t, n ="], [line("if n <= 0, return t.worth"), line(d.pick(["return worst(t.left, n - 1)", "return worst(if n % 2 = 0 then t.left else t.right, n - 1)"]))], "end function"));
    }
    const t = name(c.pre) + "t", u = name(c.pre) + "u", sum = name(c.pre) + "s", out = [line(t, ` = knots(${d.int(1, 6)}, ${d.pick([1, 2, 0.5, 9007199254740990])})`), line(u, d.hit(0.3) ? ` = ${t}` : ` = knots(${d.int(1, 4)}, 3)`), line(sum, " = 0")];
    const part = () => d.pick([t, u, `${t}.left`, `${t}.right`, `${u}.left`, `${u}.right`]), f = () => d.pick(["size_of", "worth_of"]);
    for (let k = d.int(3, 7); k > 0; k--) out.push(...[d.one(
      3, () => line(`print(${f()}(${part()}), ${f()}(${part()}), ${part()} is nothing)`), 2, () => line(`print(after(${part()}, cut(${d.pick([t, u])}, ${d.int(0, 1)})), ${f()}(${part()}))`), 1, () => line(`${d.pick([t, u])}.${d.pick(["left", "right"])} = knots(${d.int(0, 3)}, ${d.int(0, 9)})`), 1, () => line(`${d.pick([t, u])}.worth += ${d.pick([1, 0.5, -3])}`),
      1, () => line(`if ${part()} is not nothing and ${f()}(${t}) > ${d.int(0, 30)}, ${sum} += ${f()}(${part()})`), 1, () => line(`if ${t}.left is not nothing, print(${f()}(${t}.left.right), ${t}.left.worth)`),
      3, () => block(["loop ", lit(d.pick([3, 40, 300]))], [d.pick([() => line(`${sum} += ${f()}(knots(count % ${d.int(2, 5)}, count))`), () => line(`${sum} += ${f()}(${part()}) + count % 3`), () => line(`if count % 3 = 1, ${sum} += worst(knots(${d.int(2, 4)}, count), ${d.int(0, 3)})`), () => line(`if count < 9, ${t} = knot(${d.pick([t, `${t}.left`, "nothing"])}, ${d.pick([u, t, "nothing"])}, count)`), () => block(["if count % 7 = 3"], [line(`${u}.worth += count`), line(`${sum} += worth_of(${u})`)], "end if")])()], "end loop"),
      d.hit(0.2) ? 1 : 0, () => block(["try"], [block([`loop 200`], [line(`${sum} += worst(knots(3, count), if count = ${d.int(0, 199)} then 5 else 2)`)], "end loop")], "end try", [{ h: ["if it fails"], b: [line(`print("tree stopped:", problem, ${sum})`)] }]),
    )].flat());
    out.push(line(`print("trees", ${sum}, size_of(${t}), worth_of(${u}))`));
    c.spent.pure = false;
    return out;
  }
  // loops through lists of things, where a round changes the things, the list, or what's in the variable
  let toys = false;
  function walks(c) {
    if (!toys) {
      toys = true;
      defs.unshift(line("thing toy has a as number, b as number, kin as toy or nothing"));
      defs.push(block(["function bump p, by ="], [line("p.a += by"), line(d.pick(["return p.a", "return p.b - by", "p.b = p.a * 2\n  return p.b"]))], "end function"));
      defs.push(block(["function lose list ="], [line("if length(list) < 2, return 0"), line(d.pick(["gone = take(list, 0)", "gone = take(list, length(list) - 1)"])), line("return gone.a")], "end function"));
      defs.push(block(["function seen_in list ="], [line("s = 0"), block(["loop q in list"], [line("s = (s * 31 + q.a + q.b * 3) % 1000003")], "end loop"), line("return s")], "end function"));
    }
    const l = name(c.pre) + "l", m = name(c.pre) + "m", sum = name(c.pre) + "s", p = name("p_"), n = d.pick([1, 2, 5, 30, 300]);
    const out = [line(l, " = []"), block([`loop ${n}`], [line(`add toy(count % ${d.pick([3, 7, 1000])}, count * ${d.pick([1, 0.5, 3])}, nothing) to ${l}`)], "end loop"), line(m, d.hit(0.3) ? ` = ${l}` : ` = copy(${l})`), line(sum, " = 0")];
    const num1 = () => d.pick([`${p}.a`, `${p}.b`, `${p}.a * 2`, `${p}.b - ${p}.a`, "1", "0.5", "count"]), one = () => d.pick([`${l}[0]`, `${l}[-1]`, `${m}[count % length(${m})]`]);
    const act = () => [d.one(
      4, () => line(`${p}.${d.pick(["a", "b"])} ${d.pick(["=", "+=", "-="])} ${num1()}`), 4, () => line(`${sum} += ${num1()}`), 1, () => line(`if ${p}.a % 3 = ${d.int(0, 2)}, ${p}.b = ${num1()}`), 1, () => line(`${sum} += bump(${d.pick([p, one()])}, ${num1()})`), 1, () => line(`${one()}.a += ${num1()}`),
      1, () => line(`${p}.kin = ${d.pick([one(), "nothing", p, "toy(count, 1, nothing)"])}`), 1, () => block([`if ${p}.kin is not nothing`], [line(`${sum} += ${p}.kin.a`), ...(d.hit(0.3) ? [line(`${p}.kin.a = 1`)] : [])], "end if"), 0.5, () => line(`if length(${l}) < ${n + 9}, add toy(${num1()}, 2, ${d.pick([p, "nothing"])}) to ${d.pick([l, m])}`),
      0.5, () => line(`${sum} += lose(${d.pick([l, m])})`), 0.4, () => line(`if count = ${d.int(0, 3)}, ${l} = ${d.pick([m, "[toy(5, 6, nothing)]", `[${p}]`])}`), 0.4, () => line(`if count = 1, ${d.pick([l, m])}[0] = ${d.pick([p, "toy(8, 9, nothing)"])}`), 0.5, () => line(`if count < 3, ${sum} += seen_in(${d.pick([l, m])})`), 0.3, () => line(`if count = 2, sort ${l} by item.a`), 0.3, () => line(`if ${p}.a > ${d.int(2, 50)}, ${d.pick(["skip", "loopend"])}`),
    )].flat();
    for (let k = d.int(1, 3); k > 0; k--) {
      const b = []; for (let q = d.int(1, 4); q > 0; q--) b.push(...act());
      if (d.hit(0.15) && n <= 30) b.push(block([`loop o_ in ${d.pick([l, m])}`], [line(d.pick([`${sum} += o_.a * ${p}.b % 11`, `o_.b += 1`, `if o_.a > ${p}.a, ${p}.a += 1`]))], "end loop"));
      out.push(block([`loop ${p} in ${d.pick([l, l, m])}`], b, "end loop"), line(`print("walk", ${sum}, length(${l}), seen_in(${l}), seen_in(${m}))`));
    }
    c.spent.pure = false;
    return out;
  }
  // numbers that grow until they aren't exact any more, in a function that only uses what it's given
  function grower(k) {
    const me = { name: "r" + k.toString(36) + "u", params: ["w", "w"], cost: 300, pure: true }, loops = d.int(5, 60);
    const e = () => d.pick(["x", "x", "y", "i", "n", "1", "3", "7", "(x % 10)", "(y % 1000)", "(i % 3)"]), sums = () => d.pick([`x * ${d.pick([2, 3, 10, 31, 1000, 65536])} + ${e()}`, `x + y`, `x * 2 - ${e()}`, `x * x`, `x * y + 1`, `x - ${e()} * 1000003`, `floor(x / 2) + ${e()}`, `(x * ${d.pick(EDGE)} + ${e()}) % ${d.pick(EDGE)}`, `x * ${e()}`]);
    const b = [line("x = n"), line(d.pick(["y = 1", "y = m", "y = n % 7"])), line("i = 0")];
    const r = [line("i += 1")];
    const set = () => d.pick([line("x = ", sums()), line("x = ", sums()), line("x += ", e()), line("x -= ", e())]);
    for (let q = d.int(1, 3); q > 0; q--) r.push(d.hit(0.3) ? block([d.pick([`if x % ${d.int(2, 5)} = ${d.int(0, 1)}`, `if ${e()} > ${e()}`, `if y % 2 = 1 and x > 3`])], [set()], "end if", [{ h: ["else"], b: [set()] }]) : d.hit(0.3) ? block([`if ${e()} % ${d.int(2, 5)} = ${d.int(0, 1)}`], [line("x = ", sums())], "end if", d.hit(0.5) ? [{ h: ["else"], b: [line(d.pick(["y = ", "x = "]), sums())] }] : []) : d.hit(0.3) ? line(d.pick([`y = x - ${e()}`, `swap x, y`, `y += ${e()}`, `y = ${e()}`, `if x > ${d.pick(EDGE)}, x = x % ${d.pick(EDGE)}`])) : line("x = ", sums()));
    if (d.hit(0.15) && funs.some(f => f.pure && f.params.every(p => p === "w"))) { const f = d.pick(funs.filter(f => f.pure && f.params.every(p => p === "w"))); if (f.cost < 2000) { r.push(line("y = ", ex("n", f.name, "(", f.params.map((_, q) => q ? "y" : f.small ? `i % ${f.small}` : "x").join(", "), ")"))); me.cost += f.cost * loops; } }
    b.push(block([d.pick([`loop ${loops}`, `loop while i < ${loops}`, `loop while i < ${loops} and x < ${d.pick(EDGE)}`])], r, "end loop"));
    b.push(line("return ", d.pick(["x", "x", "x + y", "x % 1000007", "i", "x / 2", "x - y"])));
    defs.push(block([`function ${me.name} n, m =`], b, "end function"));
    funs.push(me);
    for (let i = d.int(2, 4); i > 0; i--) top.push(line(`print("g${k}", ${me.name}(${d.pick([0, 1, 2, 3, 7, 27, 1000, 94906267, 3037000500, "9007199254740991", "4503599627370496", -5])}, ${d.pick([1, 2, 5, 1000003, -1, 0.5])}))`));
    if (d.hit(0.5)) top.push(line("grown = 0"), block(["loop ", lit(d.pick([20, 300]))], [line(`grown = (grown + ${me.name}(count, 3)) % 1000003`)], "end loop"), line("print(\"grown\", grown)"));
  }
  // text of every kind, dictionaries, and putting things in order
  const LETTERS = ["Héllo wörld straße", "ΑΣ ΟΔΟΣ", "İstanbul ıI", "日本語 テキスト", "😀 smile 👨‍👩‍👧 x", "ǅ ﬁne", "a,b,,c", "", " ", "  two  spaces ", "line one\\nline two", "banana", "The Quick, brown FOX", "ÅÄÖ åäö", "e\u0301 é", "0123456789", "x", "Ω≈ç√∫", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaab", "a-b-c-d", "key=value;k2=v2"].map(t => JSON.stringify(t).replace(/\\\\n/g, "") );
  const BITS = ["\"a\"", "\" \"", "\",\"", "\"\"", "\"an\"", "\"é\"", "\"Σ\"", "\"aa\"", "\"語\"", "\"-\"", "\"😀\"", "\"ö\"", "\"ab\"", "\"o\"", "\"xyz\"", "newline"];
  function words(c) {
    const t = name(c.pre) + "t", u = name(c.pre) + "u", l = name(c.pre) + "l", out = [line(t, " = ", ex("t", d.pick(LETTERS))), line(u, " = ", ex("t", d.pick(LETTERS))), line(l, " = ", ex("l", "[", Array.from({ length: d.int(1, 7) }, () => d.pick([...LETTERS, ...BITS])).join(", "), "]"))];
    const tx = k => k <= 0 ? ex("t", d.hit(0.75) ? d.pick([t, u]) : d.pick([...LETTERS, ...BITS])) : d.one(
      3, () => tx(0), 2, () => ex("t", d.pick(["upper(", "lower(", "trim(", "capital(", "backwards("]), tx(k - 1), ")"), 1, () => ex("t", "replace(", tx(k - 1), ", ", d.pick(BITS), ", ", tx(0), ")"),
      2, () => ex("t", tx(k - 1), " + ", tx(k - 1)), 1, () => ex("t", "part(", tx(k - 1), ", ", lit(d.int(0, 3)), ", ", lit(d.int(0, 9)), ")"), 1, () => ex("t", "join(split(", tx(k - 1), ", ", d.pick(BITS), "), ", d.pick(BITS), ")"),
      1, () => ex("t", `"{`, d.pick([t, u]), "} {", nn(0), `}"`), 0.5, () => ex("t", "repeat(", tx(0), ", ", lit(d.int(0, 3)), ")"), 0.5, () => ex("t", "text(", nn(1), ")"), 0.3, () => ex("t", `join(${l}, `, d.pick(BITS), ")"), d.hit(0.3) ? 1 : 0, () => ex("t", t, "[", lit(d.int(-1, 3)), "]"));
    const nn = k => d.one(3, () => ex("n", "length(", tx(k - 1), ")"), 1, () => ex("n", "find(", tx(k - 1), ", ", d.pick(BITS), ")"), 1, () => num(c, 0), 1, () => ex("n", `length(${l})`), 0.5, () => ex("n", "count_of(", tx(0), ", ", d.pick(BITS.slice(0, 3)), ")"), 0.5, () => ex("n", `find(${l}, `, tx(0), ")"));
    const bb = () => d.one(2, () => ex("b", tx(1), d.pick([" has ", " = ", " != ", " < ", " > "]), tx(0)), 1, () => ex("b", d.pick(["starts(", "ends("]), tx(0), ", ", d.pick(BITS), ")"), 1, () => ex("b", `${l} has `, tx(0)), 0.5, () => ex("b", "isnumber(", tx(0), ")"));
    const list = deep => { const o = []; for (let i = d.int(1, 3); i > 0; i--) o.push(...[d.one(
      4, () => line(d.pick([t, u]), d.hit(0.5) ? " = " : " += ", tx(2)), 2, () => line("print(", tx(2), ", ", nn(1), ", ", bb(), ")"), 1, () => line(`add `, tx(1), ` to ${l}`), 1, () => line(`${l}[`, lit(0), "] = ", tx(1)), 0.7, () => line(`sort(${l})`), 0.3, () => line(`reverse(${l})`),
      0.5, () => line(`${l} = split(`, tx(1), ", ", d.pick(BITS), ")"), 1, () => block(["if ", bb()], list(0), "end if"),
      deep > 0 ? 3 : 0, () => { const ch = name("ch_"), from = d.hit(0.5) ? tx(0) : ex("l", "split(", tx(1), ", ", d.pick(BITS), ")"); return [line("seen_ = 0"), block([`loop ${ch} in `, from], [line("seen_ = (seen_ * 31 + code(", ch, " + \"?\")) % 1000003"), ...(d.hit(0.5) ? [line("if ", ch, d.pick([" = ", " != ", " > "]), d.pick(BITS), ", ", d.hit(0.5) ? line(`${u} += ${ch}`).h[0] : `seen_ += count`)] : []), ...(d.hit(0.3) ? [line("if length(", u, `) < 300, ${u} += `, ch, " + ", d.pick(BITS))] : [])], "end loop"), line("print(seen_, ", u, ")")]; },
      deep > 0 ? 1.5 : 0, () => block(["loop ", lit(d.pick([2, 5, 40]))], [line(`if length(${t}) < 400, ${t} += `, d.pick(["count", `"{count}, "`, `text(count * 0.1) + "|"`, `letter(65 + count)`, `upper(part(${u}, count, count + 2))`])), ...(d.hit(0.4) ? [line(`if length(${t}) > 30, ${t} = part(${t}, 0, 5)`)] : [])], "end loop"),
    )].flat()); return o; };
    out.push(...list(1), ...list(1), line(`print("words", ${t}, ${u}, length(${t}), ${l})`));
    return out;
  }
  function books(c) { // dictionaries
    const b = name(c.pre) + "d", n = d.pick([3, 20, 300, 2000]), key = () => d.one(4, () => ex("x", "count % ", lit(d.pick([2, 7, 50, 1000]))), 1, () => ex("x", "count * ", lit(d.pick([0.5, 0.1, -1, 1000000007]))), 2, () => ex("x", `"k{count % ${d.pick([3, 17, 500])}}"`), 1, () => ex("x", `text(count % ${d.pick([4, 9])})`), 1, () => num({ ...c, vars: [{ n: "count", k: "n", w: true }] }, 1), 0.5, () => ex("x", d.pick(LETTERS)));
    const out = [line(b, d.hit(0.6) ? " = {\"first\": 0}" : " = {\"5\": 2, \"é\": 3, \"0.5\": 1}")];
    const k1 = key(), k2 = d.hit(0.6) ? k1 : key(), r = [d.one(3, () => line(`${b}[`, k1, `] = (${b}[`, k2, "] or ", lit(d.pick([0, 1, 0.5])), ") + ", lit(d.pick([1, 2, 0.1]))), 1, () => line(`${b}[`, k1, "] = count"), 2, () => block([`if ${b} has `, k1], [line(`${b}[`, k1, "] += count")], "end if", [{ h: ["else"], b: [line(`${b}[`, k1, "] = 1")] }]), 0.15, () => line(`${b}[`, k1, "] += 1"))];
    if (d.hit(0.3)) r.push(line("if count % 7 = 3, remove ", d.hit(0.6) ? k1 : key(), ` from ${b}`));
    if (d.hit(0.2)) r.push(line(`if ${b} has `, key(), ", skip"));
    const go = block([`loop ${n}`], r, "end loop");
    out.push(d.hit(0.3) ? block(["try"], [go], "end try", [{ h: ["if it fails"], b: [line("print(\"book stopped:\", problem)")] }]) : go);
    out.push(line("sum_up = 7"), block([`loop k_ in keys(${b})`], [line(`sum_up = (sum_up * 31 + ${b}[k_] + length(k_)) % 1000003`)], "end loop"), line(`print("book", length(${b}), sum_up, part(join(keys(${b}), " "), 0, 60))`));
    if (d.hit(0.3)) out.push(line(`print(part(text(sort ${b} by value${d.hit(0.5) ? " down" : ""}), 0, 80))`));
    return out;
  }
  function orders(c) { // sorting
    const l = name(c.pre) + "l", n = d.pick([0, 1, 2, 5, 20, 21, 33, 100, 1000, 5000]), out = [line(l, " = []")], r = { ...c, vars: [{ n: "count", k: "n", w: true }] };
    const e = () => d.one(4, () => ex("n", "count * ", lit(d.pick([7919, 31, 104729])), " % ", lit(d.pick([3, 10, 1009, 65537]))), 2, () => ex("n", "count * ", lit(d.pick([7919, 31])), " % 1009 / ", lit(d.pick([2, 3, 10])), " - 20"), 1, () => ex("n", lit(n), " - count"), 1, () => num(r, 2));
    const t = d.hit(0.3), pair = pots && d.hit(0.5);
    out.push(block([`loop ${n}`], [line("add ", ...(pair ? ["pot(", e(), ", count)"] : t ? [d.pick([`"w" + count * 7919 % 1009`, `letter(97 + count * 7 % 26) + count % 5`, `upper("é") + count % 9`, `text(count * 31 % 100)`])] : [e()]), ` to ${l}`)], "end loop"));
    if (d.hit(0.2) && !pair && !t && n > 2) out.push(line(`${l}[1] = `, d.pick(["0 / 1 * -1", "1e308 * 10", "1e308 * 10 - 1e308 * 10", "-1e308 * 10", "0.1 + 0.2"])));
    if (pair) { out.push(line(d.pick([`sort ${l} by item.a`, `sort ${l} by item.a down`, `sort ${l} by a`, `sort ${l} by item.a % 7`])), line("sum_up = 1"), block([`loop v_ in ${l}`], [line("sum_up = (sum_up * 31 + v_.a + v_.b * 3) % 1000003")], "end loop")); }
    else out.push(line(d.pick([`sort(${l})`, `sort(${l})`, `${l} = sorted(${l})`, `${l} = sorted_down(${l})`, `sort ${l} by item down`])), line("sum_up = 1"), block([`loop v_ in ${l}`], [line(t ? "sum_up = (sum_up * 31 + length(v_) + code(v_ + \"?\")) % 1000003" : "sum_up = (sum_up * 31 + v_) % 1000003")], "end loop"));
    out.push(line(`print("order", sum_up, length(${l}), part(${l}, 0, ${Math.min(n, 6)}))`));
    if (!pair && d.hit(0.4)) out.push(line(`print(length(unique(${l})), ${t || !n ? 0 : `biggest(${l}), smallest(${l}), find(${l}, 7)`}, ${l} has ${t ? "\"w5\"" : "7"})`));
    return out;
  }

  const style = () => tame ? { whole: d.pick([1, 1, 1, 0.9]), big: 0, slip: 0, risky: d.hit(0.15) } : ({ whole: d.pick([1, 1, 0.95, 0.7, 0.3]), big: d.pick([0, 0, 0.05, 0.05, 0.3]), slip: d.pick([0, 0, 0, 0.1]), risky: d.hit(0.25) });
  const n = d.int(7, 13);
  for (let k = 0; k < n; k++) {
    const st = style(), spent = { cost: 1, pure: true };
    let bare = 1;
    const caught = b => safe && d.hit(bare) ? [block(["try"], b, "end try", [{ h: ["if it fails"], b: [line(`print("s${k} stopped:", problem)`)] }])] : b;
    const kind = ONLY.length ? d.pick(ONLY) : d.one(5, () => "fn", 2, () => "pure", 1.5, () => "self", 4, () => "main", 3, () => "long", 2, () => "table", 1.5, () => "grids", 1.3, () => "lanes", 1.3, () => "grower", 1.2, () => "words", 1, () => "books", 1, () => "orders", 1.5, () => "rings", 1.2, () => "trees", 1.2, () => "walks");
    bare = { lanes: 0.1, grids: 0.3, table: 0.6, long: 0.6, rings: 0.3, trees: 0.5, walks: 0.3 }[kind] ?? 1; // inside try some of the quick ways aren't used
    if (kind === "grower") { grower(k); continue; }
    const special = { long, table, grids, lanes, words, books, orders, rings, trees, walks }[kind];
    if (kind === "main" || special) {
      const c = { ...st, vars: [...shared], spent, times: 1, pre: "m" + k.toString(36), fn: false, loop: false, skip: false };
      const b = [];
      if (kind === "main") { for (let i = d.int(1, 3); i > 0; i--) b.push(begin(c)); b.push(...body(c, d.int(3, 8), 3)); }
      else { b.push(begin(c), begin(c)); b.push(...special(c)); }
      b.push(line(`print("s${k}"`, ...c.vars.slice(-6).flatMap(v => [", ", v.n]), ")"));
      top.push(...caught(b));
      continue;
    }
    const me = { name: "f" + k.toString(36) + "u", params: [], cost: 0, pure: false };
    if (kind === "self") { // calls itself
      const two = d.hit(0.4);
      me.small = two ? d.int(3, 12) : d.int(3, 90);
      me.params = ["w", "n"];
      const c = { ...st, vars: [...shared, { n: "n", k: "n", w: true }, { n: "x", k: "n", w: st.whole === 1, set: true }], spent, times: two ? 200 : 60, pre: "l", fn: true, pure: d.hit(0.7), loop: false, skip: false, risky: false };
      const b = [d.hit(0.3) ? line("if n <= ", lit(d.int(0, 2)), ", return ", any(c, 1)) : line("if not (n > ", lit(d.int(0, 2)), "), return ", any(c, 1)), ...body(c, d.int(0, 2), 1)];
      const again = k2 => ex("n", me.name, "(n - ", lit(k2), ", ", any(c, 1), ")");
      b.push(line("return ", two ? ex("n", again(1), d.pick([" + ", " - "]), again(2)) : d.hit(0.4) ? again(d.int(1, 3)) : ex("n", "(", any(c, 1), d.pick([" + ", " - ", " * "]), again(1), ") % ", lit(d.pick([97, 1009, 1000000007])))));
      me.cost = (two ? 600 : 90) + spent.cost; me.pure = c.pure && spent.pure;
      defs.push(block([`function ${me.name} n, x =`], b, "end function"));
    } else {
      const ps = [], vars = [];
      for (let i = d.int(1, 3); i > 0; i--) { const k2 = d.one(4, () => "w", 2, () => "n", kind === "pure" ? 0 : 1.5, () => d.pick(["l", "lw"]), pots && kind !== "pure" ? 1 : 0, () => "p"); const nm = "a" + i; ps.push({ nm, k2 }); me.params.push(k2); vars.push(k2[0] === "l" ? { n: nm, k: "l", w: k2 === "lw", len: 5, set: true } : k2 === "p" ? { n: nm, k: "p" } : { n: nm, k: "n", w: k2 === "w", set: d.hit(0.6) }); }
      const c = { ...st, vars: [...(kind === "pure" ? [] : shared), ...vars], spent, times: 1, pre: "l", fn: true, pure: kind === "pure", loop: false, skip: false };
      const b = body(c, d.int(kind === "pure" ? 1 : 3, kind === "pure" ? 4 : 7), kind === "pure" ? 2 : 3);
      if (kind === "fn" && d.hit(0.35)) b.push(...d.pick([long, long, table, grids, lanes, words, books, orders, rings, trees, walks])(c));
      b.push(line("return ", any(c, 2)));
      me.cost = spent.cost; me.pure = kind === "pure" && spent.pure;
      const kinds = ps.every(p => p.k2 === "w" || p.k2 === "n") && d.hit(0.3);
      defs.push(block([`function ${me.name} ${ps.map(p => p.nm + (kinds ? " as number" : "")).join(", ")}${kinds ? " gives number" : ""} =`], b, "end function"));
    }
    funs.push(me);
    const c = { ...st, vars: [...shared], spent: { cost: 0, pure: true }, times: 0.001, pre: "q", fn: false, loop: false, skip: false };
    if (me.params.includes("p")) c.vars.push({ n: "pot(1, 2.5)", k: "p" });
    for (let i = d.int(1, 3); i > 0; i--) {
      const was = funs.splice(0, funs.length - 1);
      const e = call(c, 1);
      funs.unshift(...was);
      if (e) top.push(...caught([line(`print("s${k}", `, e, ", g_a, g_b, g_c, g_l, g_m)")]));
    }
  }
  top.push(line("print(\"end\", g_a, g_b, g_c, g_l, g_m)"));
  return [...defs, ...top];
}

// ---- building and running ----
let busy = 0;
const waiting = [];
const turn = async job => { if (busy >= AT_ONCE) await new Promise(r => waiting.push(r)); busy++; try { return await job(); } finally { busy--; waiting.shift()?.(); } };
const start = (cmd, args, env, most) => new Promise(done => {
  const p = spawn(cmd, args, { env: { ...process.env, ...env }, stdio: ["ignore", "pipe", "pipe"] });
  let out = "", err = "", late = false;
  const t = setTimeout(() => { late = true; p.kill(); }, most);
  p.stdout.on("data", x => { if (out.length < 4e6) out += x; }); p.stderr.on("data", x => { if (err.length < 1e6) err += x; });
  p.on("error", e => { err += e; });
  p.on("close", code => { clearTimeout(t); done({ out: out.replace(/\r/g, ""), err: err.replace(/\r/g, ""), code, late }); });
});
const WAYS = { quick: {}, decimals: { LAKEREK_DECIMALS: "1" }, plain: { LAKEREK_PLAIN: "1" }, ...(OLD ? { old: { LAKEREK_PLAIN: "1" } } : {}) }, EVERY = Object.keys(WAYS);
const base = { LAKEREK_NO_OPEN: "1", LAKEREK_NO_ASK: "1", LAKEREK_STRICT: "1" };
for (const w of ["LAKEREK_PLAIN", "LAKEREK_DECIMALS"]) delete process.env[w];
if (SHOW) { for (let s = FIRST; s < FIRST + HOW_MANY; s++) console.log(`# program ${s}\n` + write(make(s)).join("\n") + "\n"); process.exit(0); }
const room = KEEP ? resolve(KEEP) : mkdtempSync(join(tmpdir(), "odd-"));
async function go(src, way, where) {
  const dir = join(room, where, way);
  mkdirSync(dir, { recursive: true });
  const file = join(dir, "odd.lak"), exe = join(dir, "odd" + EXT);
  writeFileSync(file, src);
  rmSync(exe, { force: true });
  const b = await turn(() => start(way === "old" ? resolve(OLD) : EXE, ["build", file], { ...base, ...WAYS[way] }, 120000));
  if (!existsSync(exe)) return { bad: (b.out + b.err).slice(0, 3000) || "nothing was made", ours: /Lakerek bug/.test(b.out + b.err) || b.late };
  const r = await turn(() => start(exe, [], base, 20000)), q = b.err.indexOf("QUICK");
  // how deep calls can go depends on how much room each one takes, so that number may differ
  return { said: `${r.out}\n--- exit ${r.code}\n${r.err}`.replace(/(called each other |and )\d+( times| more)/g, "$1many$2"), late: r.late, refused: q >= 0 ? b.err.slice(q, q + 900) : "" };
}
const differ = (a, b) => !a.bad && !b.bad && !a.late && !b.late && a.said !== b.said;
function firstGap(a, b) {
  const x = a.split("\n"), y = b.split("\n");
  for (let i = 0; i < Math.max(x.length, y.length); i++) if (x[i] !== y[i]) return [(x[i] ?? "(nothing)").slice(0, 200), (y[i] ?? "(nothing)").slice(0, 200)];
  return ["", ""];
}

// ---- making a wrong program smaller ----
async function smaller(tree, still, until) {
  tree = structuredClone(tree);
  let tries = 0;
  const ok = async () => { if (Date.now() > until) return false; tries++; return await still(write(tree).join("\n") + "\n"); };
  const cutDown = async list => { // takes out as many as it can, big pieces first
    for (let n = Math.max(1, list.length >> 1); n >= 1; n >>= 1) {
      for (let i = list.length - n; i > -n; i -= n) {
        const at = Math.max(0, i), was = list.splice(at, Math.min(n, n + i));
        if (!await ok()) list.splice(at, 0, ...was);
        if (Date.now() > until) return;
      }
    }
    for (let i = list.length - 1; i >= 0; i--) {
      const s = list[i];
      if (!s?.b) continue;
      let gone = false;
      for (const inner of [s.b, ...s.e.map(e => e.b)]) { // only what's in it
        list.splice(i, 1, ...inner);
        if (await ok()) { gone = true; break; }
        list.splice(i, inner.length, s);
      }
      if (gone) continue;
      for (let k = s.e.length - 1; k >= 0; k--) { const was = s.e.splice(k, 1); if (!await ok()) s.e.splice(k, 0, ...was); }
      await cutDown(s.b);
      for (const e of s.e) await cutDown(e.b);
    }
  };
  const simpler = async parts => {
    for (let i = 0; i < parts.length; i++) {
      const e = parts[i];
      if (typeof e === "string") continue;
      const kids = e.p.filter(x => typeof x !== "string" && x.k === e.k);
      const short = e.k === "n" && !(e.p.length === 1 && /^\(?-?\d{1,3}\)?$/.test(e.p[0])) ? [lit(1), lit(0), lit(2)] : e.k === "b" && e.p.length > 1 ? [ex("b", "true")] : [];
      let done = false;
      for (const t of [...short, ...kids]) { parts[i] = t; if (await ok()) { done = true; break; } parts[i] = e; }
      if (done && parts[i].p.length > 1) { i--; continue; }
      if (!done) await simpler(e.p);
      if (Date.now() > until) return;
    }
  };
  const lines = async list => { for (const s of list) { await simpler(s.h); if (s.b) { await lines(s.b); for (const e of s.e) { await simpler(e.h); await lines(e.b); } } } };
  for (let size = 1 / 0; ;) {
    await cutDown(tree);
    await lines(tree);
    const now = write(tree).join("\n").length;
    if (now >= size || Date.now() > until) break;
    size = now;
  }
  return { text: write(tree).join("\n"), tries };
}

// ---- all of them ----
const began = Date.now();
const wrong = [];
let done = 0, invalid = 0, slow = 0;
async function one(seed) {
  const tree = make(seed), src = write(tree).join("\n") + "\n", where = "p" + seed;
  const [quick, decimals, plain, old] = await Promise.all(EVERY.map(w => go(src, w, where)));
  done++;
  const clean = () => { if (!KEEP) rmSync(join(room, where), { recursive: true, force: true }); };
  if (plain.bad && !plain.ours) { invalid++; if (invalid < 6) console.log(`program ${seed} isn't a good one: ${plain.bad.slice(0, 700)}`); return clean(); }
  const found = [], small = where + "s";
  for (const [w, r] of [["quick", quick], ["decimals", decimals], ["plain", plain]]) if (r.bad) found.push({ why: `${w} can't be built: ${r.bad.slice(0, 900)}`, test: async s => (await go(s, w, small)).ours });
  if (quick.refused) found.push({ why: `the quick code was refused: ${quick.refused}`, test: async s => !!(await go(s, "quick", small)).refused });
  else if (decimals.refused) found.push({ why: `the quick code without whole numbers was refused: ${decimals.refused}`, test: async s => !!(await go(s, "decimals", small)).refused });
  const gap = (x, y, a, b) => found.push({ why: `${x} and ${y} differ:\n    ${x}: ${firstGap(a.said, b.said)[0]}\n    ${y}: ${firstGap(a.said, b.said)[1]}`, test: async s => { const [p, q] = await Promise.all([go(s, x, small), go(s, y, small)]); return differ(p, q); } });
  if (differ(decimals, plain)) gap("decimals", "plain", decimals, plain);
  if (differ(quick, decimals)) gap("quick", "decimals", quick, decimals);
  if (old && differ(plain, old)) gap("plain", "old", plain, old);
  if (quick.late || decimals.late || plain.late) { slow++; if (!(quick.late && decimals.late && plain.late)) console.log(`program ${seed}: one of them took over 20 seconds (quick ${!!quick.late}, decimals ${!!decimals.late}, plain ${!!plain.late})`); }
  for (const f of found) { f.seed = seed; f.tree = tree; wrong.push(f); console.log(`\nprogram ${seed}: ${f.why}`); }
  clean();
}
const seeds = Array.from({ length: HOW_MANY }, (_, i) => FIRST + i);
await Promise.all(Array.from({ length: Math.max(1, Math.ceil(AT_ONCE / 2)) }, async () => { while (seeds.length) await one(seeds.shift()); }));
console.log(`\n${done} programs in ${Math.round((Date.now() - began) / 1000)} seconds: ${wrong.length} differences${invalid ? `, ${invalid} that weren't good programs` : ""}${slow ? `, ${slow} too slow to compare` : ""}`);
for (const f of wrong.slice(0, SHRINK)) {
  const r = await smaller(f.tree, f.test, Date.now() + 300000);
  console.log(`\n---- program ${f.seed}, made smaller in ${r.tries} tries (${f.why.split("\n")[0].slice(0, 100)}) ----\n${r.text}`);
  const all = await Promise.all(EVERY.map(w => go(r.text + "\n", w, "end"))), [q, n] = all;
  for (const [w, x] of EVERY.map((w, i) => [w, all[i]])) console.log(`  ${w}: ${(x.bad || x.said).trim().split("\n").slice(0, 9).join("\n      ").slice(0, 900)}`);
  if (q.refused || n.refused) console.log("  " + (q.refused || n.refused));
}
if (!KEEP) rmSync(room, { recursive: true, force: true });
process.exit(wrong.length || invalid === done ? 1 : 0);
