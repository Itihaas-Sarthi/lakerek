// The same work in Lakerek and in Rust that was written to be quick. Needs node and Rust.
//   node tests/speed/compare.mjs            all of them, 5 times each, the best time counts
//   node tests/speed/compare.mjs text sort  only these          (TIMES=10 for more times)
// Some of the Rust programs use every core and some use one. When it's one, Lakerek is also measured with one core (LAKEREK_ONE).
// The Rust programs are made with everything Rust has for speed: opt-level 3, lto, one piece, and for exactly this processor.
import { spawnSync } from "node:child_process";
import { mkdtempSync, readdirSync, rmSync, writeFileSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
const here = dirname(fileURLToPath(import.meta.url)), exe = process.platform === "win32" ? ".exe" : "";
const lak = resolve(process.env.LAK || join(here, "../../lakerek" + exe)), times = +(process.env.TIMES || 5);
const all = readdirSync(here).filter(f => f.endsWith(".lak")).map(f => f.slice(0, -4));
const names = process.argv.slice(2).length ? process.argv.slice(2) : all;
const room = mkdtempSync(join(tmpdir(), "lakerek-speed-"));
const env = { ...process.env, LAKEREK_NO_OPEN: "1", LAKEREK_NO_ASK: "1" };
const run = (what, args = [], more = {}) => { const began = process.hrtime.bigint(), r = spawnSync(what, args, { encoding: "utf8", env: { ...env, ...more }, cwd: room }); return { ms: Number(process.hrtime.bigint() - began) / 1e6, said: (r.stdout || "").trim().replace(/\s+/g, " "), ok: r.status === 0, why: r.stderr }; };
let wrong = 0;
try {
  for (const n of names) {
    writeFileSync(join(room, n + ".lak"), readFileSync(join(here, n + ".lak")));
    const a = run(lak, ["build", n + ".lak"]);
    const b = run("rustc", ["--edition", "2021", "-C", "opt-level=3", "-C", "target-cpu=native", "-C", "codegen-units=1", "-C", "panic=abort", "-C", "lto=fat", "-o", "rust_" + n + exe, join(here, n + ".rs")]);
    if (!a.ok || !b.ok) { console.log(n.padEnd(11), "couldn't be made:", (a.ok ? b : a).why); wrong++; continue; }
    const makes = [n, "rust_" + n], best = [Infinity, Infinity, Infinity], said = [];
    if (!readFileSync(join(here, n + ".rs"), "utf8").includes("thread")) {
      writeFileSync(join(room, n + "_one.lak"), readFileSync(join(here, n + ".lak")));
      if (run(lak, ["build", n + "_one.lak"], { LAKEREK_ONE: "1" }).ok) makes.push(n + "_one");
    }
    for (let i = 0; i < times; i++) makes.forEach((p, k) => { const r = run(join(room, p + exe)); best[k] = Math.min(best[k], r.ms); said[k] = r.said; });
    const same = said.every(s => s === said[0]);
    if (!same) wrong++;
    const by = best[0] / best[1];
    console.log(n.padEnd(11), "Lakerek", best[0].toFixed(0).padStart(5), "ms   Rust", best[1].toFixed(0).padStart(5), "ms  ", by <= 0.95 ? `${(1 / by).toFixed(1)}x quicker than Rust` : by < 1.05 ? "the same" : `${by.toFixed(1)}x slower than Rust`, makes[2] ? `  (Lakerek on one core, like the Rust: ${best[2].toFixed(0)} ms)` : "  (both on every core)", same ? "" : `\n  DIFFERENT ANSWERS: ${said[0].slice(0, 80)} and ${said[1].slice(0, 80)}`);
  }
} finally { rmSync(room, { recursive: true, force: true }); }
process.exit(wrong ? 1 : 0);
