// Talks to `lakerek editor` and `lakerek debugger` the way a real editor does. No packages needed.
import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, realpathSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const home = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const ends = process.platform === 'win32' ? '.exe' : '';
export const exe = process.env.LAK ? resolve(existsSync(process.env.LAK) ? process.env.LAK : process.env.LAK + ends) : join(home, 'lakerek' + ends);
export const wait = ms => new Promise(r => setTimeout(r, ms));

let bad = 0;
export function check(what, yes, got) {
  if (yes) return console.log('ok    ' + what);
  bad++;
  console.log('FAIL  ' + what + (got === undefined ? '' : '\n        got: ' + String(typeof got === 'string' ? got : JSON.stringify(got)).slice(0, 700)));
}
export function finish() {
  console.log(bad ? `\n${bad} went wrong` : '\nEverything works');
  process.exit(bad ? 1 : 0);
}
// a folder with some files in it, gone again at the end
export function folder(files) {
  const dir = realpathSync.native(mkdtempSync(join(tmpdir(), 'lakerek editor ')));
  for (const [n, t] of Object.entries(files)) writeFileSync(join(dir, n), t);
  process.on('exit', () => { try { rmSync(dir, { recursive: true, force: true }); } catch {} });
  return dir;
}
// starts Lakerek and gives back  send(message)  and  next(test): the next message that fits
export function start(word) {
  const p = spawn(exe, [word], { stdio: ['pipe', 'pipe', 'inherit'], env: { ...process.env, LAKEREK_NO_OPEN: '1', LAKEREK_ADDRESS: '127.0.0.1' } });
  const got = [], waiting = [];
  let left = Buffer.alloc(0);
  const all = [];
  p.stdout.on('data', d => {
    left = Buffer.concat([left, d]);
    for (;;) {
      const top = left.indexOf('\r\n\r\n');
      if (top < 0) return;
      const size = +/Content-Length: (\d+)/i.exec(left.subarray(0, top).toString())[1];
      if (left.length < top + 4 + size) return;
      const m = JSON.parse(left.subarray(top + 4, top + 4 + size).toString());
      left = left.subarray(top + 4 + size);
      all.push(m);
      const k = waiting.findIndex(w => w.test(m));
      if (k >= 0) waiting.splice(k, 1)[0].done(m); else got.push(m);
    }
  });
  const ended = new Promise(r => p.on('exit', c => r(c)));
  return {
    p, all, ended,
    send(m) {
      const b = Buffer.from(JSON.stringify(m));
      p.stdin.write(`Content-Length: ${b.length}\r\n\r\n`);
      p.stdin.write(b);
    },
    next(test, ms = 60000) {
      const k = got.findIndex(test);
      if (k >= 0) return Promise.resolve(got.splice(k, 1)[0]);
      return new Promise((done, no) => {
        const w = { test, done: m => { clearTimeout(t); done(m); } };
        const t = setTimeout(() => { waiting.splice(waiting.indexOf(w), 1); no(new Error('no answer came: ' + test)); }, ms);
        waiting.push(w);
      });
    },
    forget() { got.length = 0; },
  };
}
