// Speed may never change an answer. This makes odd programs full of text work (letters of every size, empty texts, texts and lists that change
// while they're gone through, lists with two names, functions that change what they were given), builds each one the quick way and without
// anything quick (LAKEREK_PLAIN), and looks whether they print the same, stop with the same mistake and give the same exit code.
//
//   node tests/odd_texts.mjs                    10 programs
//   node tests/odd_texts.mjs 100 --seed 500     100 programs, from number 500 on. The same number always gives the same program
//   --exe path/to/lakerek.exe    another Lakerek      --at-once 2    how many builds at once
//   --show                       only print the programs
import { spawn } from "node:child_process";
import { mkdtempSync, writeFileSync, rmSync } from "node:fs";
import { join, dirname, resolve } from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";

const argv = process.argv.slice(2);
const opt = (n, d) => { const k = argv.indexOf("--" + n); return k < 0 ? d : argv.splice(k, 2)[1]; };
const SHOW = argv.includes("--show") && argv.splice(argv.indexOf("--show"), 1);
const EXT = process.platform === "win32" ? ".exe" : "";
const EXE = resolve(opt("exe", process.env.LAKEREK || join(dirname(fileURLToPath(import.meta.url)), "..", "lakerek" + EXT)));
const AT_ONCE = +opt("at-once", 2), FIRST = +opt("seed", 1), HOW_MANY = +(argv[0] || 10);

const WORDS = ["", "a", "b", "ab", "aab", ",", ", ", ";", " ", "  ", "a,b,,c", "one two  three", "Abc Xyz", "नमस्ते", "é", "ß", "😀", "a😀b", "İ", "Σας", "0", "12", "-3.5", "1e3", "x,1;y,2", ",,", "'", "\\\\", "aaaaab", "The quick brown fox", "न,म,é"];
const SIGNS = ["", ",", ";", " ", "a", "b", "aa", "ab", ", ", "é", "न", "😀", "'", "\\\\", "aab"];
const NUMBERS = ["0", "1", "2", "3", "5", "-1", "0.5", "2.5", "7", "100", "19.99", "1000000", "-12", "1 / 3", "0.1 + 0.2"];

function program(seed) {
  let a = (seed * 2654435761) >>> 0;
  const r = () => { a = (a + 0x6D2B79F5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
  const n = k => Math.floor(r() * k), hit = p => r() < p, pick = l => l[n(l.length)];
  const q = w => `"${w}"`;
  let scope, out, deep, loops, names = 0, funs = [];
  const line = s => out.push("  ".repeat(deep) + s);
  const sign = () => hit(0.06) ? pick(["newline", "letter(13)", "letter(34)"]) : hit(0.1) ? pick(scope.t) : q(pick(SIGNS));
  const list = d => hit(0.75) ? pick(scope.l) : hit(0.6) ? `split(${text(d + 1)}, ${sign()})` : `[${Array.from({ length: 1 + n(4) }, () => text(d + 2)).join(", ")}]`;
  const number = d => {
    const k = n(d > 2 ? 4 : 10);
    if (k < 2) return pick(NUMBERS);
    if (k < 4) return loops ? "count" : pick(scope.n);
    if (k < 6) return `length(${text(d + 1)})`;
    if (k === 6) return `length(${list(d + 1)})`;
    if (k === 7) return `(${number(d + 1)} ${pick(["+", "-", "*"])} ${number(d + 1)})`;
    if (k === 8) return `code(${text(d + 1)})`;
    return `find(${text(d + 1)}, ${text(d + 1)})`;
  };
  const place = d => hit(0.5) ? pick(["0", "1", "2", "3"]) : loops && hit(0.6) ? "count" : number(d + 1);
  const text = d => {
    const k = n(d > 2 ? 9 : 25);
    if (k < 3) return q(pick(WORDS));
    if (k < 9) return pick(scope.t);
    if (k < 12) return `(${text(d + 1)} + ${hit(0.3) ? number(d + 2) : text(d + 1)}${hit(0.4) ? " + " + text(d + 2) : ""})`;
    if (k === 12) return `upper(${text(d + 1)})`;
    if (k === 13) return `lower(${text(d + 1)})`;
    if (k === 14) return `trim(${text(d + 1)})`;
    if (k === 15) return `part(${text(d + 1)}, ${place(d)}, ${place(d)})`;
    if (k === 16 || k === 17) return `${pick(scope.t)}[${place(d)}]`;
    if (k === 18) return `replace(${text(d + 1)}, ${sign()}, ${text(d + 2)})`;
    if (k === 19) return `reverse(${text(d + 1)})`;
    if (k === 20) return `join(${list(d + 1)}, ${sign()})`;
    if (k === 21) return `${pick(scope.l)}[${place(d)}]`;
    if (k === 22) return `letter(${hit(0.7) ? `code(${pick(scope.t)}) + ${n(4)}` : number(d + 1)})`;
    if (k === 23 && funs.length) { const f = pick(funs); return `${f}(${text(d + 2)}, ${number(d + 2)})`; }
    return `"<{${pick(scope.t)}}|{${pick(scope.n)}}>"`;
  };
  const check = d => {
    const k = n(d > 1 ? 7 : 9);
    if (k < 3) return `${text(d + 1)} ${pick(["=", "!=", "<", ">=", "=", "!="])} ${text(d + 1)}`;
    if (k === 3) return `${text(d + 1)} has ${text(d + 2)}`;
    if (k === 4) return `${pick(["starts", "ends"])}(${text(d + 1)}, ${text(d + 2)})`;
    if (k === 5) return `${number(d + 1)} ${pick(["<", ">=", "="])} ${number(d + 1)}`;
    if (k === 6) return `${pick(scope.l)} has ${text(d + 2)}`;
    if (k === 7) return `not (${check(d + 1)})`;
    return `(${check(d + 1)}) ${pick(["and", "or"])} (${check(d + 1)})`;
  };
  const inside = (more, size) => {
    const was = scope;
    scope = { t: [...was.t, ...(more.t || [])], n: [...was.n], l: [...was.l], own: was.own };
    deep++;
    for (let i = 0; i < size; i++) statement();
    deep--;
    scope = was;
  };
  const statement = () => {
    const k = n(deep > 3 ? 11 : 19);
    if (k < 4) { const t = pick(scope.own.t); line(`${t} = ${hit(0.55) ? `${t} + ${hit(0.5) ? number(1) : text(1)}${hit(0.5) ? " + " + text(1) : ""}` : text(0)}`); line(`if length(${t}) > 200, ${t} = part(${t}, 3, 40)`); return; }
    if (k === 4) { line(`${pick(scope.own.n)} = ${number(0)}`); return; }
    if (k === 5) { line(`if ${check(0)}, ${pick(scope.own.n)} += 1`); return; }
    if (k === 6) { const l = pick(scope.own.l); line(`add ${text(1)} to ${l}`); line(`if length(${l}) > 20, ${l} = ["x", "y"]`); return; }
    if (k === 7) { line(`${pick(scope.own.l)}[${place(1)}] = ${text(1)}`); return; }
    if (k === 8) { line(`${pick(scope.own.l)} = ${hit(0.5) ? `split(${text(1)}, ${sign()})` : pick(scope.l)}`); return; }
    if (k === 9) { line(`print(${[text(0), number(1), ...(hit(0.3) ? [list(1)] : [])].join(", ")})`); return; }
    if (k === 10) { if (loops && hit(0.3)) line(`if ${check(1)}, ${pick(["loopend", "skip"])}`); else line(`print(${check(0)})`); return; }
    if (k < 13) { line(`if ${check(0)}`); inside({}, 1 + n(2)); if (hit(0.4)) { line("else"); inside({}, 1 + n(2)); } line("end if"); return; }
    const w = "w" + ++names;
    const over = k < 15 ? `split(${hit(0.6) ? pick(scope.t) : text(1)}, ${sign()})` : k === 15 ? (hit(0.6) ? pick(scope.t) : text(1)) : k === 16 ? pick(scope.l) : null;
    line(over ? `loop ${w} in ${over}` : `loop ${1 + n(6)}`);
    const was = loops; loops = (loops || 0) + 1;
    if (hit(0.3)) { deep++; line(`if count > ${2 + n(8)}, loopend`); deep--; }
    inside(over ? { t: [w] } : {}, 1 + n(3));
    loops = was;
    line("end loop");
  };
  out = []; deep = 0;
  for (const [t, w] of [["t1", 9], ["t2", 29], ["t3", 13]]) line(`${t} = ${q(hit(0.5) ? WORDS[w] : pick(WORDS))}`);
  line("n1 = 0"); line("n2 = 2"); line(`l1 = ["a", "", "é", "b,c"]`); line(`l2 = split("x y z", " ")`);
  const all = { t: ["t1", "t2", "t3"], n: ["n1", "n2"], l: ["l1", "l2"] };
  for (let i = 1; i <= 4; i++) {
    const own = hit(0.5) ? { t: ["p", "s"], n: ["k"], l: ["m"] } : { t: ["p", "s", "t1"], n: ["k", "n1"], l: ["m", "l1"] };
    line(`function f${i} p k =`);
    deep++; line(`s = ""`); line(`m = ["q", p]`); deep--;
    loops = 0;
    scope = { t: ["p", "s", "t1", "t2"], n: ["k", "n1"], l: ["m", "l1"], own: hit(0.4) ? { t: ["s"], n: ["k"], l: ["m"] } : own };
    inside({}, 1 + n(4));
    deep++; line(`return ${hit(0.5) ? pick(["p", "s"]) : text(1)}`); deep--;
    line("end function");
    funs.push("f" + i);
  }
  for (let b = 0; b < 10; b++) {
    loops = 0; scope = { ...all, own: all };
    if (b < 9) { line("try"); inside({}, 2 + n(4)); line("if it fails"); line("  print(problem)"); line("end try"); } else for (let i = 0; i < 5; i++) statement();
    line(`print("${b}", t1, t2, t3, n1, n2, l1, l2)`);
  }
  return out.join("\n") + "\n";
}

const DIR = mkdtempSync(join(tmpdir(), "odd-texts-"));
const run = (cmd, args, env, ms) => new Promise(done => {
  const p = spawn(cmd, args, { cwd: DIR, env: { ...process.env, LAKEREK_NO_OPEN: "1", LAKEREK_NO_ASK: "1", LAKEREK_STRICT: "1", ...env }, windowsHide: true });
  let said = ""; p.stdout.on("data", d => said += d); p.stderr.on("data", d => said += d);
  const t = setTimeout(() => { said = "(never finished)"; p.kill(); }, ms);
  p.on("close", code => { clearTimeout(t); done({ said, code }); });
});
let good = 0, bad = 0, refused = 0;
async function one(seed) {
  const code = program(seed);
  if (SHOW) return console.log(`# ${seed}\n${code}`);
  const all = [];
  for (const [how, env] of [["quick", {}], ["plain", { LAKEREK_PLAIN: "1" }]]) {
    const f = `p${seed}_${how}`;
    writeFileSync(join(DIR, f + ".lak"), code);
    const b = await run(EXE, ["build", f + ".lak"], env, 300000);
    if (b.code || b.said.includes("QUICK")) { refused++; console.log(`REFUSED ${seed} (${how})\n${b.said.slice(0, 1500)}`); return; }
    const o = await run(join(DIR, f + EXT), [], {}, 20000);
    all.push({ said: o.said.split(f).join("program").split("\r").join("<CR>"), code: o.code });
  }
  const [x, y] = all;
  if (x.said === y.said && x.code === y.code) { good++; return; }
  bad++;
  const p = x.said.split("\n"), s = y.said.split("\n"), k = p.findIndex((l, i) => l !== s[i]);
  console.log(`DIFFERENT ${seed}: exit ${x.code} and ${y.code}, line ${k + 1}\n  quick: ${(p[k] || "").slice(0, 300)}\n  plain: ${(s[k] || "").slice(0, 300)}`);
}
let next = FIRST;
await Promise.all(Array.from({ length: SHOW ? 1 : AT_ONCE }, async () => { while (next < FIRST + HOW_MANY) await one(next++); }));
if (!SHOW) console.log(`${good} programs give the same answers both ways${bad ? `, ${bad} don't` : ""}${refused ? `, ${refused} couldn't be made` : ""}`);
rmSync(DIR, { recursive: true, force: true });
process.exit(bad || refused ? 1 : 0);
