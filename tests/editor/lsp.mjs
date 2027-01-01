// Tests  lakerek editor : asks everything an editor asks, about real files, and checks the answers.   node tests/editor/lsp.mjs
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { readFileSync, writeFileSync } from 'node:fs';
import { check, finish, folder, start } from './talk.mjs';

const enemies = `# how strong an enemy is
function strength level =
  return level * 2
end function
private secret = 5
`;
const game = `import "enemies"

# somebody in the game
thing player has name, health
score = 0
hero = player("Sam", 10)
wide = 3

# makes a number twice as big
function twice n =
  answer = n * 2
  return answer
end function
function player.hit n =
  me.health = me.health - n
end function
function boxy wide, tall or 5 =
  return wide * tall
end function
test "twice works"
  expect twice(2) = 4
end test

hero.hit(3)
print("😀 {hero.name} has {score} and {twice(4)}") # score and hero in a note
print(strength(2) + boxy(wide = 2))
score = score + twice(wide)
print(clamp(score, 1, 9))
`;
const other = `import "enemies"
print(strength(9))
`;
const dir = folder({ 'game.lak': game, 'enemies.lak': enemies, 'other.lak': other, 'alone.lak': 'function strength x = x\nprint(strength(1))\n' });
const uri = n => pathToFileURL(join(dir, n)).href;
const G = uri('game.lak');
const lines = t => t.split('\n');
// where a word is: the n-th time it comes in the text
function at(text, word, n = 1, more = 0) {
  let i = -1;
  while (n--) i = text.indexOf(word, i + 1);
  const before = text.slice(0, i).split('\n');
  return { line: before.length - 1, character: before.at(-1).length + more };
}

const s = start('editor');
let id = 0;
async function ask(method, params) {
  const my = ++id;
  s.send({ jsonrpc: '2.0', id: my, method, params });
  const r = await s.next(m => m.id === my);
  return r.error ? { error: r.error } : r.result;
}
const tell = (method, params) => s.send({ jsonrpc: '2.0', method, params });
const doc = { uri: G };
const same = u => decodeURIComponent(u).toLowerCase().replace('file:///', '').replace(/\\/g, '/');
const mistakes = async v => (await s.next(m => m.method === 'textDocument/publishDiagnostics' && same(m.params.uri) === same(G) && m.params.version === v)).params.diagnostics;
// does the edits of a rename or a fix, and gives back the new text
function edited(text, edits) {
  const L = lines(text);
  const off = p => L.slice(0, p.line).reduce((a, l) => a + l.length + 1, 0) + p.character;
  return [...edits].sort((a, b) => off(b.range.start) - off(a.range.start)).reduce((t, e) => t.slice(0, off(e.range.start)) + e.newText + t.slice(off(e.range.end)), text);
}
const changes = (r, n) => Object.entries(r.changes || {}).find(x => same(x[0]) === same(uri(n)))?.[1] || [];

try {
  const hi = await ask('initialize', { processId: null, rootUri: pathToFileURL(dir).href, capabilities: { textDocument: { completion: { completionItem: { snippetSupport: true } } } }, initializationOptions: { wait: 50 } });
  check('says what it can do', hi.capabilities.hoverProvider && hi.capabilities.renameProvider.prepareProvider && hi.serverInfo.name === 'lakerek', hi);
  tell('initialized', {});
  tell('textDocument/didOpen', { textDocument: { uri: G, languageId: 'lakerek', version: 1, text: game } });
  let d = await mistakes(1);
  check('a good program has no mistakes', d.filter(x => x.severity === 1).length === 0, d);

  // hover
  const hover = async (w, n, more) => (await ask('textDocument/hover', { textDocument: doc, position: at(game, w, n, more) }))?.contents.value || '';
  let h = await hover('twice', 2);
  check('hover on a function shows its inputs, its note and what it gives', h.includes('function twice n') && h.includes('`n` is a number') && h.includes('Gives back a number') && h.includes('makes a number twice as big'), h);
  h = await hover('hero');
  check('hover on a variable shows what it holds', h.includes('hero: a player'), h);
  h = await hover('.name', 1, 1);
  check('hover on a part, inside text after an emoji', h.includes('name: text') && h.includes('part of every `player`'), h);
  h = await hover('clamp');
  check('hover on a built-in word shows an example', h.includes('Built into Lakerek') && h.includes('clamp('), h);
  h = await hover('return');
  check('hover on a keyword says what it does', h.includes('Gives a value back'), h);
  h = await hover('answer');
  check('hover on a name only one function uses', h.includes('Only used inside `twice`'), h);
  h = await hover('score and hero');
  check('nothing for a word in a note', h === '', h);

  // suggestions
  const list = async p => { const r = await ask('textDocument/completion', { textDocument: doc, position: p }); return Array.isArray(r) ? r : r?.items || []; };
  let c = await list(at(game, 'hero.hit', 1, 5));
  check('after  hero.  come its parts and functions', ['name', 'health', 'hit'].every(n => c.some(x => x.label === n)) && c.length === 3, c.map(x => x.label));
  c = await list(at(game, 'answer = n', 1, 9));
  check('suggests your own names, built-in words and ready-made blocks', ['n', 'answer', 'twice', 'player', 'score', 'strength', 'clamp', 'print', 'loop'].every(n => c.some(x => x.label === n)), c.length);
  check('built-in words come with an example', c.find(x => x.label === 'clamp')?.detail.includes('clamp('));
  c = await list({ line: 7, character: 0 });
  check('a block to fill in at the start of a line', c.find(x => x.label === 'function')?.insertTextFormat === 2 && c.find(x => x.label === 'function').insertText.includes('end function'));
  c = await list(at(game, 'score and hero', 1, 3));
  check('no suggestions in notes', c.length === 0, c.length);

  // signature help
  const sig = p => ask('textDocument/signatureHelp', { textDocument: doc, position: p });
  let g = await sig(at(game, 'boxy(wide', 1, 5));
  check('says what goes into a function', g?.signatures[0].label === 'boxy(wide, tall)' && g.activeParameter === 0, g);
  g = await sig(at(game, 'clamp(score, 1', 1, 14));
  const m = g?.signatures[0].parameters[1]?.label;
  check('says what goes into a built-in word, and which one you are at', g?.activeParameter === 1 && Array.isArray(m) && /^\d+$/.test(g.signatures[0].label.slice(...m)), g);

  // go to definition
  const def = p => ask('textDocument/definition', { textDocument: doc, position: p });
  let f = await def(at(game, 'twice(2'));
  check('jumps to a function', f && same(f.uri) === same(G) && f.range.start.line === at(game, 'function twice').line && f.range.start.character === 9, f);
  f = await def(at(game, 'strength'));
  check('jumps to a function in another file', f && same(f.uri) === same(uri('enemies.lak')) && f.range.start.line === 1, f);
  f = await def(at(game, '"enemies"', 1, 2));
  check('jumps to an imported file', f && same(f.uri) === same(uri('enemies.lak')), f);
  f = await def(at(game, 'me.health', 1, 4));
  check('jumps to the thing that has the part', f && f.range.start.line === 3 && f.range.start.character === lines(game)[3].indexOf('health'), f);
  f = await def(at(game, 'wide * tall'));
  check('an input is not mixed up with a shared variable of the same name', f && f.range.start.line === at(game, 'function boxy').line, f);

  // references
  const uses = p => ask('textDocument/references', { textDocument: doc, position: p, context: { includeDeclaration: true } });
  let r = await uses(at(game, 'twice n'));
  check('finds every use, also inside {  } in text, and not in notes', r.length === 4, r); // made, test, text, score
  r = await uses(at(game, 'strength'));
  check('finds uses in other programs that import the same file', r.length === 3 && r.some(x => same(x.uri) === same(uri('other.lak'))) && !r.some(x => same(x.uri) === same(uri('alone.lak'))), r);
  r = await uses(at(game, 'wide'));
  check('uses of the shared `wide` leave the input `wide` alone', r.length === 2, r);
  r = await ask('textDocument/documentHighlight', { textDocument: doc, position: at(game, 'score') });
  check('marks the same name in this file', r.length === 5, r);

  // rename
  const rename = (p, n) => ask('textDocument/rename', { textDocument: doc, position: p, newName: n });
  let w = await rename(at(game, 'strength'), 'toughness_of');
  check('renames in every file', edited(enemies, changes(w, 'enemies.lak')).includes('function toughness_of level') && edited(other, changes(w, 'other.lak')).includes('print(toughness_of(9))') && edited(game, changes(w, 'game.lak')).includes('print(toughness_of(2)'), w);
  w = await rename(at(game, 'health'), 'lives');
  let t = edited(game, changes(w, 'game.lak'));
  check('renames a part', t.includes('has name, lives') && t.includes('me.lives = me.lives - n'), w);
  w = await rename(at(game, 'boxy wide', 1, 6), 'across');
  t = edited(game, changes(w, 'game.lak'));
  check('renames an input, also where it is used by name', t.includes('function boxy across') && t.includes('return across * tall') && t.includes('boxy(across = 2)') && t.includes('\nwide = 3'), w);
  w = await rename(at(game, 'print'), 'say_it');
  check('never renames a Lakerek word', w.error?.message.includes('Lakerek word'), w);
  w = await rename(at(game, 'twice n'), 'print');
  check('never makes a name out of a Lakerek word', w.error?.message.includes('Lakerek word'), w);
  w = await rename(at(game, 'twice n'), 'score');
  check('never uses a name twice', w.error?.message.includes('already used'), w);
  w = await rename(at(game, 'twice n'), '2 many');
  check('says what a name looks like', w.error?.message.includes('A name is'), w);
  w = await ask('textDocument/prepareRename', { textDocument: doc, position: at(game, 'hero') });
  check('says which word gets renamed', w.start?.character === 0 && w.end?.character === 4, w);

  // lists
  const y = await ask('textDocument/documentSymbol', { textDocument: doc });
  check('lists what is in the file', ['player', 'twice', 'player.hit', 'score'].every(n => y.some(x => x.name === n)) && y.find(x => x.name === 'twice').range.end.line === at(game, 'end function').line, y);
  const z = await ask('workspace/symbol', { query: 'stren' });
  check('finds functions in the whole folder', z.length === 2 && z.some(x => same(x.location.uri) === same(uri('alone.lak'))), z);
  const k = await ask('textDocument/semanticTokens/full', { textDocument: doc });
  check('gives colours', k.data.length % 5 === 0 && k.data.length > 200 && k.data.every(n => n >= 0));

  // mistakes, from the text in the editor and not the file on the disk
  const wrong = game.replace('print(clamp(score, 1, 9))', 'prnt(score)\nif score > 3\n  print("big")');
  tell('textDocument/didChange', { textDocument: { uri: G, version: 2 }, contentChanges: [{ text: wrong }] });
  d = await mistakes(2);
  const e = d.find(x => x.message.includes('prnt'));
  check('shows a mistake while you type', e?.severity === 1 && lines(wrong)[e.range.start.line].slice(e.range.start.character, e.range.end.character) === 'prnt' && e.message.includes('What to do'), d);
  const acts = (range, only) => ask('textDocument/codeAction', { textDocument: doc, range, context: { diagnostics: [], ...(only ? { only } : {}) } });
  let q = await acts(e.range);
  const one = q.find(x => x.title.startsWith('Fix it for me'));
  check('offers to fix one mistake', one && edited(wrong, changes(one.edit, 'game.lak')).includes('\nprint(score)\nif'), q);
  const every = q.find(x => x.title.startsWith('Fix all'));
  const good = every && edited(wrong, changes(every.edit, 'game.lak'));
  check('offers to fix them all', good?.includes('print(score)') && good.includes('end if'), q);
  q = await acts({ start: { line: 0, character: 0 }, end: { line: 0, character: 0 } });
  check('offers nothing on a line without a mistake', q.length === 0, q);
  q = await acts({ start: { line: 0, character: 0 }, end: { line: 0, character: 0 } }, ['source.fixAll']);
  check('fixes everything on save, when the editor asks', q.length === 1 && q[0].kind === 'source.fixAll', q);
  h = (await ask('textDocument/hover', { textDocument: doc, position: at(wrong, 'hero') }))?.contents.value || '';
  check('still knows what things are when there is a mistake', h.includes('hero: a player'), h);

  // a mistake in an imported file, after it is saved
  tell('textDocument/didChange', { textDocument: { uri: G, version: 3 }, contentChanges: [{ text: game }] });
  await mistakes(3);
  writeFileSync(join(dir, 'enemies.lak'), enemies.replace('strength', 'toughness'));
  tell('textDocument/didSave', { textDocument: { uri: uri('enemies.lak') } });
  d = await mistakes(3);
  check('looks again when an imported file is saved', d.some(x => x.severity === 1 && x.message.includes('strength')), d);
  writeFileSync(join(dir, 'enemies.lak'), enemies);

  // tidy
  const messy = 'if 1 < 2\nprint( "a" )\n   print("b")\nend if\n';
  tell('textDocument/didChange', { textDocument: { uri: G, version: 4 }, contentChanges: [{ text: messy }] });
  const n = await ask('textDocument/formatting', { textDocument: doc, options: { tabSize: 2, insertSpaces: true } });
  check('tidies the file', edited(messy, n) === 'if 1 < 2\n  print("a")\n  print("b")\nend if\n', edited(messy, n));
  tell('textDocument/didChange', { textDocument: { uri: G, version: 5 }, contentChanges: [{ range: { start: { line: 1, character: 7 }, end: { line: 1, character: 10 } }, text: '"😀x"' }, { text: messy.replace('"a"', '"😀"') }] });
  const n2 = await ask('textDocument/formatting', { textDocument: doc, options: {} });
  check('counts emoji the way editors do', edited(messy.replace('"a"', '"😀"'), n2).includes('  print("😀")\n'), n2);

  // half-written programs never break it
  let v = 5;
  for (const x of ['', '"', 'print("{', 'a.', '.', '# ', 'function', 'function  =', 'thing', 'thing x has', '"""\nhey', 'loop x in', 'hero.\n)', "print('a", '{', 'x = [1, (2', 'when', 'é = 1\nprint(é)', '\r\n\r\nx = 1\r\n']) {
    tell('textDocument/didChange', { textDocument: { uri: G, version: ++v }, contentChanges: [{ text: x }] });
    const L = x.split('\n'), end = { line: L.length - 1, character: L.at(-1).length };
    for (const q of ['hover', 'completion', 'signatureHelp', 'definition', 'references', 'documentSymbol', 'semanticTokens/full', 'prepareRename']) await ask('textDocument/' + q, { textDocument: doc, position: end });
    await ask('textDocument/codeAction', { textDocument: doc, range: { start: { line: 0, character: 0 }, end }, context: { diagnostics: [] } });
  }
  check('half-written programs never break it', s.p.exitCode === null);
  const no = await ask('textDocument/nonsense', {});
  check('says so when it is asked something it cannot do', no.error?.code === -32601, no);
  check('the files on the disk are never changed', readFileSync(join(dir, 'game.lak'), 'utf8') === game);
  await ask('shutdown', null);
  tell('exit');
  check('stops when the editor says so', (await s.ended) === 0);
} catch (e) {
  check(String(e.stack || e), false);
}
s.p.kill();
finish();
