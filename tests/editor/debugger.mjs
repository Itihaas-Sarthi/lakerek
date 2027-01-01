// Tests  lakerek debugger : starts real programs, stops them at lines, looks at their variables and steps.   node tests/editor/debugger.mjs
import { join } from 'node:path';
import { spawn } from 'node:child_process';
import { check, finish, folder, start, wait } from './talk.mjs';

const game = `import "helper"
# a small game
thing player has name, health
score = 0
hero = player("Sam", 10)
names = ["Bo", "Al, the \\"great\\"", "Cy"]
ages = {"Sam": 5}
function double n =
  answer = n * 2
  return answer
end function
loop 6
  score = score + count + 1
end loop
loop name in names
  print("hey {name}")
end loop
print(double(score))
print(helped(3))
who = ask("who? ")
print("bye {who}")
print(names[score])
`;
const helper = `function helped x =
  y = x + 1
  return y
end function
`;
const forever = 'n = 0\nloop\n  n = n + 1\n  wait(0.005)\nend loop\n';
const caught = 'x = [1]\ntry\n  print(x[5])\nif it fails\n  print("ok")\nend try\nquit()\n';
const wrong = 'print("a")\nprnt("b")\n';
const jobs = 'function work n =\n  total = n + 1\n  print(total)\nend function\nstart work(1)\nstart work(2)\nwait for all\nprint("all done")\n';
const page = 'page "Hi"\n  text "hello"\nend page\n';
const live = 'live votes = 0\npage "Votes"\n  button "Vote", votes += 1\nend page\n';
const args = 'print(args())\nif length(args()) > 0, print("given")\n';
const dir = folder({ 'game.lak': game, 'helper.lak': helper, 'forever.lak': forever, 'caught.lak': caught, 'wrong.lak': wrong, 'jobs.lak': jobs, 'args.lak': args, 'page.lak': page, 'live.lak': live });
const line = (t, x) => t.split('\n').findIndex(l => l.includes(x)) + 1;

// one debugging session, the way an editor does it
async function session(file, { breaks = {}, filters = ['problems'], terminal = false, ...more } = {}) {
  const s = start('debugger');
  let seq = 0;
  const d = {
    s, out: '',
    async ask(command, args = {}) {
      const my = ++seq;
      s.send({ seq: my, type: 'request', command, arguments: args });
      return s.next(m => m.type === 'response' && m.request_seq === my);
    },
    event: (name, ms) => s.next(m => m.type === 'event' && m.event === name, ms),
    text: kind => s.all.filter(m => m.event === 'output' && (!kind || m.body.category === kind)).map(m => m.body.output).join(''),
    async stopped() {
      const e = (await d.event('stopped')).body;
      const f = (await d.ask('stackTrace', { threadId: e.threadId })).body.stackFrames;
      return { ...e, line: f[0]?.line, frames: f };
    },
    async vars(frame = 1) {
      const out = {};
      for (const sc of (await d.ask('scopes', { frameId: frame })).body.scopes) {
        const v = (await d.ask('variables', { variablesReference: sc.variablesReference })).body.variables;
        out[sc.name] = Object.fromEntries(v.map(x => [x.name, x]));
      }
      return out;
    },
    open: async ref => Object.fromEntries((await d.ask('variables', { variablesReference: ref })).body.variables.map(x => [x.name, x.value])),
    sum: async (e, context = 'watch') => { const r = await d.ask('evaluate', { expression: e, frameId: 1, context }); return r.success ? r.body.result : 'no: ' + r.message; },
    async end() {
      const t = s.ended;
      s.send({ seq: ++seq, type: 'request', command: 'disconnect', arguments: { terminateDebuggee: true } });
      return Promise.race([t, wait(8000).then(() => 'still there')]);
    },
  };
  const hi = await d.ask('initialize', { adapterID: 'lakerek', linesStartAt1: true, supportsRunInTerminalRequest: terminal });
  d.can = hi.body;
  const launched = d.ask('launch', { program: join(dir, file), ...more });
  if (terminal) {
    // the editor opens its own terminal
    const r = await s.next(m => m.type === 'request' && m.command === 'runInTerminal');
    d.runs = spawn(r.arguments.args[0], r.arguments.args.slice(1), { cwd: r.arguments.cwd, env: { ...process.env, ...r.arguments.env }, stdio: ['pipe', 'pipe', 'pipe'] });
    d.shown = '';
    d.runs.stdout.on('data', x => (d.shown += x));
    s.send({ seq: ++seq, type: 'response', request_seq: r.seq, command: 'runInTerminal', success: true, body: {} });
  }
  const ready = await Promise.race([d.event('initialized').then(() => true), launched.then(r => (r.success ? new Promise(() => {}) : false))]);
  if (ready) {
    d.breaks = {};
    for (const [f, b] of Object.entries(breaks)) d.breaks[f] = (await d.ask('setBreakpoints', { source: { path: join(dir, f) }, breakpoints: b.map(x => (typeof x === 'number' ? { line: x } : x)) })).body.breakpoints;
    await d.ask('setExceptionBreakpoints', { filters });
    await d.ask('configurationDone');
  }
  d.launched = await launched;
  return d;
}

async function whole() {
  const inFunction = line(game, 'answer = n');
  const d = await session('game.lak', { breaks: {
    'game.lak': [2, inFunction, { line: line(game, 'score = score'), condition: 'count = 3 and hero.name = "Sam"' }, { line: line(game, 'hey'), logMessage: 'now {name}' }, line(game, 'end function')],
    'helper.lak': [2],
  } });
  check('breakpoints: a line with a note moves to the next line that runs', d.breaks['game.lak'][0].verified && d.breaks['game.lak'][0].line === 4, d.breaks);
  check('and `end function` is no place to stop', !d.breaks['game.lak'][4].verified && d.breaks['game.lak'][4].message.includes('Nothing happens'), d.breaks);
  let p = await d.stopped();
  check('stops at a breakpoint', p.reason === 'breakpoint' && p.line === 4 && p.frames[0].source.path.endsWith('game.lak'), p);
  await d.ask('next', { threadId: 1 });
  p = await d.stopped();
  check('goes to the next line', p.reason === 'step' && p.line === 5, p);
  await d.ask('next', { threadId: 1 });
  await d.stopped();
  await d.ask('next', { threadId: 1 });
  await d.stopped();
  await d.ask('continue', { threadId: 1 });
  p = await d.stopped();
  let v = await d.vars();
  check('stops only when the condition is true', p.line === line(game, 'score = score') && v['In this loop'].count.value === '3' && v.Shared.score.value === '6', v);
  check('shows shared variables', v.Shared.hero.value === 'player(name: "Sam", health: 10)' && v.Shared.hero.type === 'a player', v.Shared);
  let o = await d.open(v.Shared.names.variablesReference);
  check('opens a list', o['[0]'] === '"Bo"' && o['[1]'] === '"Al, the "great""' && o['[2]'] === '"Cy"', o);
  o = await d.open(v.Shared.hero.variablesReference);
  check('opens a thing', o.name === '"Sam"' && o.health === '10', o);
  o = await d.open(v.Shared.ages.variablesReference);
  check('opens a dictionary', o.Sam === '5', o);
  check('works out sums', (await d.sum('hero.health * 2 + 1')) === '21' && (await d.sum('names[0] = "Bo" and not score > 100')) === 'true' && (await d.sum('length(names)')) === '3' && (await d.sum('hero.name', 'hover')) === '"Sam"' && (await d.sum('nobody')).includes("There's no `nobody` here"), await d.sum('hero.health * 2 + 1'));
  await d.ask('continue', { threadId: 1 });
  p = await d.stopped();
  v = await d.vars();
  check('stops inside a function and shows its input', p.line === inFunction && p.frames[0].name === 'double' && v['In this function'].n.value === '21', { p, v });
  check('says who called it', p.frames.length === 2 && p.frames[1].line === line(game, 'print(double') && p.frames[1].name === 'The program', p.frames);
  check('a breakpoint that only talks', d.text('console').includes('now Bo\nnow Al, the "great"\nnow Cy'), d.text('console'));
  await d.ask('next', { threadId: 1 });
  p = await d.stopped();
  v = await d.vars();
  check("shows a function's own variables", p.line === inFunction + 1 && v['In this function'].answer.value === '42', v);
  await d.ask('stepOut', { threadId: 1 });
  p = await d.stopped();
  check('steps out of a function', p.line === line(game, 'print(helped') && p.frames.length === 1, p);
  check('what it printed comes before the stop', d.text('stdout').includes('hey Cy\n42\n'), d.text('stdout'));
  await d.ask('stepIn', { threadId: 1 });
  p = await d.stopped();
  check('steps into a function in another file', p.line === 2 && p.frames[0].name === 'helped' && p.frames[0].source.path.endsWith('helper.lak'), p);
  await d.ask('continue', { threadId: 1 });
  await d.s.next(m => m.event === 'output' && m.body.output.includes('who?'));
  check('no peeking while it runs', !(await d.ask('evaluate', { expression: 'score', context: 'hover' })).success);
  await d.ask('evaluate', { expression: 'Zoe', context: 'repl' });
  p = await d.stopped();
  check('answers a question from the debug console', d.text('stdout').includes('bye Zoe'), d.text('stdout'));
  const why = (await d.ask('exceptionInfo', { threadId: 1 })).body.description;
  check('stops at a problem, with the message', p.reason === 'exception' && p.line === line(game, 'names[score]') && p.text.includes('What to do') && why === p.text, p);
  v = await d.vars();
  check('shows the variables at a problem', v.Shared.score.value === '21' && v.Shared.who.value === '"Zoe"', v);
  await d.ask('continue', { threadId: 1 });
  check('says how it ended', (await d.event('exited')).body.exitCode === 1 && !!(await d.event('terminated')));
  check('stops when the editor says so', (await d.end()) === 0);
}
async function endless() {
  const d = await session('forever.lak', { stopOnEntry: true });
  let p = await d.stopped();
  check('can stop at the very start', p.reason === 'entry' && p.line === 1, p);
  await d.ask('continue', { threadId: 1 });
  await wait(300);
  await d.ask('pause', { threadId: 1 });
  p = await d.stopped();
  const n = +(await d.vars()).Shared.n.value;
  check('pauses a program that is running', p.reason === 'pause' && n > 1, { p, n });
  await d.ask('setBreakpoints', { source: { path: join(dir, 'forever.lak') }, breakpoints: [{ line: 4, hitCondition: '10' }] });
  await d.ask('continue', { threadId: 1 });
  p = await d.stopped();
  const m = +(await d.vars()).Shared.n.value;
  check('takes a new breakpoint while running, and stops the tenth time', p.line === 4 && (m === n + 9 || m === n + 10), { n, m });
  await d.ask('terminate');
  check('can be stopped', !!(await d.event('terminated')));
  await d.end();
}
async function small() {
  let d = await session('caught.lak', { filters: ['problems', 'caught'] });
  let p = await d.stopped();
  check('can stop at a problem that `try` catches', p.reason === 'exception' && p.line === 3, p);
  await d.ask('continue', { threadId: 1 });
  check('and then the program goes on', (await d.event('exited')).body.exitCode === 0 && d.text('stdout').includes('ok'), d.text());
  await d.end();
  d = await session('caught.lak');
  check('and by default it does not stop there', (await d.event('exited')).body.exitCode === 0 && !d.s.all.some(m => m.event === 'stopped'));
  await d.end();
}
async function broken() {
  let d = await session('wrong.lak');
  check('a program with a mistake says so and does not start', !d.launched.success && d.launched.message.includes("can't run yet") && d.text('stderr').includes("I don't know the word `prnt`"), [d.launched, d.text()]);
  await d.end();
  d = await session('nothere.lak');
  check('a program that is not there says so', !d.launched.success && d.launched.message.includes("can't find"), d.launched);
  await d.end();
}
async function together() {
  const d = await session('jobs.lak', { breaks: { 'jobs.lak': [2] } });
  const seen = [];
  for (let i = 0; i < 2; i++) {
    const p = await d.stopped();
    seen.push((await d.vars())['In this function'].n.value);
    check('stops in a function that runs beside the rest', p.line === 2 && p.threadId > 1 && p.frames[0].name === 'work', p);
    await d.ask('continue', { threadId: p.threadId });
  }
  check('each of them stops once', seen.sort().join() === '1,2' && (await d.ask('threads')).body.threads.length === 3, seen);
  await d.event('exited');
  check('and it all finishes', d.text('stdout').includes('all done'), d.text());
  await d.end();
}
async function plain() {
  let d = await session('args.lak', { noDebug: true, args: ['one', 'two'], breaks: { 'args.lak': [1] } });
  check('runs without stopping when asked, with its words', (await d.event('exited')).body.exitCode === 0 && d.text('stdout').includes('one') && d.text('stdout').includes('given') && !d.s.all.some(m => m.event === 'stopped'), d.text());
  await d.end();
  d = await session('forever.lak', { noDebug: true });
  await wait(1500);
  await d.ask('terminate');
  check('and that can be stopped too', !!(await d.event('terminated', 9000)));
  await d.end();
  d = await session('page.lak', { breaks: { 'page.lak': [2] } });
  check('a page runs in the browser, and it says so', (await d.event('exited')).body.exitCode === 0 && d.text('console').includes('pages run in the browser'), d.text());
  await d.end();
  d = await session('live.lak');
  await wait(500);
  await d.ask('terminate');
  check('a shared page can be stopped', d.launched.success && !!(await d.event('terminated', 9000)), d.text());
  await d.end();
  d = await session('game.lak', { terminal: true, console: 'integratedTerminal', breaks: { 'game.lak': [line(game, 'print("bye')] } });
  for (let i = 0; !d.shown.includes('who?'); i++) { if (i > 1500) throw new Error('it never asked: ' + d.shown + d.text()); await wait(20); }
  d.runs.stdin.write('Kim\n');
  const p = await d.stopped();
  check("runs in the editor's own terminal, where you type answers", p.reason === 'breakpoint' && (await d.vars()).Shared.who.value === '"Kim"', p);
  await d.ask('terminate');
  check('and can be stopped there', !!(await d.event('terminated')));
  await d.end();
}

try {
  const all = await Promise.allSettled([whole(), endless(), small(), broken(), together(), plain()]);
  for (const r of all) if (r.status === 'rejected') check(String(r.reason?.stack || r.reason), false);
} catch (e) {
  check(String(e.stack || e), false);
}
finish();
