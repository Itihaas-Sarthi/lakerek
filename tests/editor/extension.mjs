// Tests the VS Code extension without VS Code: a small stand-in for VS Code loads it, and the real Lakerek answers.   node tests/editor/extension.mjs
import { createRequire } from 'node:module';
import Module from 'node:module';
import { join, dirname } from 'node:path';
import { pathToFileURL, fileURLToPath } from 'node:url';
import { existsSync, mkdirSync, readFileSync } from 'node:fs';
import { check, exe, finish, folder, wait } from './talk.mjs';

const text = 'thing player has name, health\nhero = player("Sam", 10)\nfunction twice n =\n  return n * 2\nend function\nprint(twice(3))\nprnt(hero.name)\n';
const dir = folder({ 'game.lak': text });

// ---- the stand-in ----
class Position { constructor(line, character) { Object.assign(this, { line, character }); } }
class Range { constructor(a, b, c, d) { this.start = a instanceof Position ? a : new Position(a, b); this.end = a instanceof Position ? b : new Position(c, d); } }
const holds = (...names) => class { constructor(...a) { names.forEach((n, i) => (this[n] = a[i])); } };
const Uri = { parse: s => ({ toString: () => s, fsPath: fileURLToPath(s) }), file: p => Uri.parse(pathToFileURL(p).href) };
const on = {}, had = {}, commands = {}, shown = [], painted = [], sent = [], started = [];
const listen = n => f => { (on[n] ||= []).push(f); return { dispose() {} }; };
const fire = (n, x) => (on[n] || []).forEach(f => f(x));
const provider = n => (...a) => { had[n] = a.find(x => typeof x === 'object' && !Array.isArray(x)); return { dispose() {} }; };
const found = new Map();
const names = [...readFileSync(join(dirname(fileURLToPath(import.meta.url)), '../../vscode/server.js'), 'utf8').matchAll(/L\.(register\w+)/g)].map(m => m[1]);
class WorkspaceEdit { constructor() { this.all = []; } replace(uri, range, newText) { this.all.push({ uri, range, newText }); } }
let settings = { path: exe };
const vscode = {
  Position, Range, Uri, WorkspaceEdit,
  Location: holds('uri', 'range'), Hover: holds('contents', 'range'), Diagnostic: holds('range', 'message', 'severity'), CompletionItem: holds('label', 'kind'), MarkdownString: holds('value'), SnippetString: holds('value'),
  SignatureHelp: class {}, SignatureInformation: holds('label', 'documentation'), ParameterInformation: holds('label', 'documentation'), DocumentHighlight: holds('range'), CodeAction: holds('title', 'kind'),
  DocumentSymbol: holds('name', 'detail', 'kind', 'range', 'selectionRange'), SymbolInformation: holds('name', 'kind', 'containerName', 'location'), DebugAdapterExecutable: holds('command', 'args'),
  TextEdit: { replace: (range, newText) => ({ range, newText }) },
  DiagnosticSeverity: { Error: 0, Warning: 1 }, OverviewRulerLane: { Right: 4 }, CodeActionKind: { QuickFix: { value: 'quickfix' }, SourceFixAll: { value: 'source.fixAll' } },
  languages: { createDiagnosticCollection: () => ({ set: (u, l) => found.set(u.toString(), l), delete: u => found.delete(u.toString()), dispose() {} }), ...Object.fromEntries(names.map(n => [n, provider(n)])) },
  window: {
    createTextEditorDecorationType: () => ({}), visibleTextEditors: [], terminals: [], showErrorMessage: t => shown.push(t), showInformationMessage: t => shown.push(t),
    onDidChangeTextEditorSelection: listen('select'), onDidChangeActiveTextEditor: listen('active'),
    createTerminal: name => { const t = { name, show() {}, sendText: x => sent.push(x) }; vscode.window.terminals.push(t); return t; },
  },
  workspace: {
    workspaceFolders: [{ uri: Uri.file(dir), name: 'test' }], textDocuments: [], getConfiguration: () => ({ get: k => settings[k] }), getWorkspaceFolder: () => vscode.workspace.workspaceFolders[0],
    onDidOpenTextDocument: listen('open'), onDidChangeTextDocument: listen('change'), onDidSaveTextDocument: listen('save'), onDidCloseTextDocument: listen('close'),
  },
  commands: { registerCommand: (n, f) => { commands[n] = f; return { dispose() {} }; }, executeCommand: async n => started.push(n) },
  debug: { registerDebugAdapterDescriptorFactory: provider('adapter'), registerDebugConfigurationProvider: provider('config'), startDebugging: async (f, c) => started.push(c) },
};
const real = Module._load;
Module._load = function (n, ...r) { return n === 'vscode' ? vscode : real.call(this, n, ...r); };

const file = join(dir, 'game.lak');
const doc = {
  uri: Uri.file(file), fileName: file, languageId: 'lakerek', version: 1, now: text, saves: 0,
  getText() { return this.now; }, get lineCount() { return this.now.split('\n').length; }, async save() { this.saves++; },
  lineAt(l) { const t = this.now.split('\n')[l]; return { text: t, range: new Range(l, 0, l, t.length) }; },
};
const editor = { document: doc, selection: { active: new Position(0, 0) }, setDecorations: (d, l) => painted.splice(0, painted.length, ...l) };
vscode.workspace.textDocuments.push(doc);
vscode.window.activeTextEditor = editor;
vscode.window.visibleTextEditors.push(editor);
const until = async (f, ms = 20000) => { for (let t = 0; t < ms; t += 20) { if (await f()) return true; await wait(20); } return false; };
const key = doc.uri.toString();

try {
  const require = createRequire(import.meta.url);
  const x = require('../../vscode/extension.js');
  const p = require('../../vscode/package.json');
  x.activate({ subscriptions: [] });
  check('shows the mistakes when a file is opened', await until(() => found.get(key)?.length === 1), found.get(key));
  const d = found.get(key)[0];
  check('with what to do, painted red at the end of the line', d.message.includes('What to do') && d.severity === 0 && painted[0]?.renderOptions.after.contentText.includes('write: print(hero.name)'), d);
  check('the words come after the end of the line, never inside your code', painted[0].range.start.character === 'prnt(hero.name)'.length, painted);
  const h = await had.registerHoverProvider.provideHover(doc, new Position(1, 1));
  check('hover', h.contents.value.includes('hero: a player'), h);
  let c = await had.registerCompletionItemProvider.provideCompletionItems(doc, new Position(6, 10));
  check('suggestions after a dot', c.map(i => i.label).join() === 'name,health', c);
  c = await had.registerCompletionItemProvider.provideCompletionItems(doc, new Position(7, 0));
  check('ready-made blocks', c.find(i => i.label === 'loop')?.insertText?.value.includes('end loop') && c.find(i => i.label === 'twice').kind === 2);
  const s = await had.registerSignatureHelpProvider.provideSignatureHelp(doc, new Position(5, 12));
  check('what goes into a function', s.signatures[0].label === 'twice(n)' && s.activeParameter === 0, s);
  const f = await had.registerDefinitionProvider.provideDefinition(doc, new Position(5, 8));
  check('go to definition', f.range.start.line === 2 && f.uri.fsPath.toLowerCase() === file.toLowerCase(), f);
  check('find every use', (await had.registerReferenceProvider.provideReferences(doc, new Position(5, 8))).length === 2);
  check('the outline', (await had.registerDocumentSymbolProvider.provideDocumentSymbols(doc)).map(i => i.name).join() === 'player,hero,twice');
  check('find in the folder', (await had.registerWorkspaceSymbolProvider.provideWorkspaceSymbols('twi'))[0]?.name === 'twice');
  check('rename', (await had.registerRenameProvider.provideRenameEdits(doc, new Position(5, 8), 'dbl')).all.length === 2);
  check('rename says why not', await had.registerRenameProvider.prepareRename(doc, new Position(3, 3)).then(() => false, e => e.message.includes('Lakerek word')));
  const a = await had.registerCodeActionsProvider.provideCodeActions(doc, new Range(6, 0, 6, 0), {});
  check('fix it for me', a[0]?.title === 'Fix it for me: print(hero.name)' && a[0].edit.all[0].newText === 'print(hero.name)' && a[0].isPreferred, a);

  // typing
  const type = (now, change) => { doc.now = now; doc.version++; fire('change', { document: doc, contentChanges: [change] }); };
  type(text.replace('prnt', 'prin'), { text: '', range: new Range(6, 3, 6, 4) });
  check('a mistake hides while you type on its line', found.get(key).length === 0, found.get(key));
  await wait(1500);
  check('and stays hidden until the line is finished', found.get(key).length === 0, found.get(key));
  fire('select', { textEditor: editor, selections: [{ active: new Position(0, 0) }] });
  await wait(2000);
  check('it waits 5 seconds after that', found.get(key).length === 0, found.get(key));
  check('and then shows it', await until(() => found.get(key).length === 1, 8000), found.get(key));

  // an old mistake may not come back before the line is checked again
  const bad = doc.now;
  type(bad + 'x', { text: 'x', range: new Range(6, 15, 6, 15) });
  type(bad + 'x\n', { text: '\n', range: new Range(6, 16, 6, 16) });
  type(bad + 'x\np', { text: 'p', range: new Range(7, 0, 7, 0) });
  check('on the next line, the old mistake does not jump back', found.get(key).length === 0, found.get(key));
  await wait(4000);
  check('it is still quiet 4 seconds later', found.get(key).length === 0, found.get(key));
  check('and it comes after 5', await until(() => found.get(key).some(e => e.range.start.line === 6), 8000), found.get(key));
  type('\n' + doc.now, { text: '\n', range: new Range(0, 0, 0, 0) });
  check('mistakes move along with their lines', found.get(key).some(e => e.range.start.line === 7), found.get(key));
  type(bad, { text: '', range: new Range(0, 0, 1, 0) });
  await wait(100);

  // colours
  const rules = JSON.parse(readFileSync(join(dirname(fileURLToPath(import.meta.url)), '../../vscode/syntaxes/lakerek.tmLanguage.json'), 'utf8')).patterns;
  const keyword = rules.filter(r => r.name === 'keyword.control.lakerek').map(r => r.match).join(' ');
  check('the colours have rules for names, and your own table is not a keyword', rules.some(r => r.name === 'meta.word.name.lakerek') && /\bloop\b/.test(keyword) && !/\|table\b/.test(keyword.replace(/end\)[^)]*\)/, '')));

  const has = (word, kind) => rules.find(r => /^support\.function\./.test(r.name || '') && new RegExp(r.match.replace('(?i)', ''), 'i').test(word + '("x")'))?.name === 'support.function.' + kind + '.lakerek';
  check('each kind of function has its own colour', has('print', 'show') && has('ask', 'ask') && has('add', 'change') && has('upper', 'pick') && has('save', 'files') && has('circle', 'draw') && p.contributes.configurationDefaults['editor.tokenColorCustomizations'].textMateRules.every(r => [].concat(r.scope).every(s => s.endsWith('.lakerek'))));

  // making a new file
  const opened = []; let why;
  vscode.window.showTextDocument = async d => opened.push(d.fsPath);
  vscode.workspace.openTextDocument = async u => u;
  vscode.window.showInputBox = async o => { why = o.validateInput; return 'shop'; };
  await commands['lakerek.newFile']();
  check('New Lakerek file makes one and opens it', readFileSync(join(dir, 'shop.lak'), 'utf8') === 'print("Hello")\n' && opened[0].toLowerCase() === join(dir, 'shop.lak').toLowerCase(), opened);
  check('it never takes the name of a file you have', why('game').includes('already there') && why('game.lak').includes('already there') && why('a/b') && why(' ') && why('new one') === null);
  mkdirSync(join(dir, 'inside'));
  await commands['lakerek.newFile'](Uri.file(join(dir, 'inside')));
  check('a right click on a folder puts it in that folder', existsSync(join(dir, 'inside', 'shop.lak')));
  vscode.window.showInputBox = async () => undefined;
  await commands['lakerek.newFile']();
  check('Esc makes nothing', opened.length === 2, opened);

  // running
  await commands['lakerek.run']();
  check('the Run button runs it in the terminal', sent[0].includes(' run "' + file + '"') && doc.saves === 1, sent);
  await commands['lakerek.debug']();
  check('F5 starts the debugger, with no launch.json', started[0].type === 'lakerek' && started[0].program === file, started);
  const conf = had.config.resolveDebugConfiguration(vscode.workspace.workspaceFolders[0], {});
  check('an empty launch.json is filled in', conf.program === file && conf.console === 'integratedTerminal' && conf.cwd === dir, conf);
  const ad = had.adapter.createDebugAdapterDescriptor();
  check('the debugger is Lakerek itself', ad.command === exe && ad.args[0] === 'debugger', ad);
  const uses = p.contributes;
  check('package.json knows about breakpoints and F5', uses.breakpoints[0].language === 'lakerek' && uses.debuggers[0].type === 'lakerek' && uses.commands.every(c => commands[c.command]) && uses.keybindings.every(k => commands[k.command]));
  settings = { path: join(dir, 'gone', 'lakerek.exe') };
  check('a wrong place in Settings falls back to the one the computer knows', had.adapter.createDebugAdapterDescriptor().command === 'lakerek');
  fire('close', doc);
  check('closing a file takes its mistakes away', !found.has(key));
  check('nothing to complain about', shown.length === 0, shown);
  x.deactivate();
} catch (e) {
  check(String(e.stack || e), false);
}
finish();
