// Lakerek for VS Code: shows mistakes 5 seconds after you finish a line and paints them red.
// The work is done by `lakerek editor` (server.js talks to it) and `lakerek debugger` (debugger.js).
const vscode = require('vscode');
const fs = require('fs');
const path = require('path');
const { Server } = require('./server');
const { debugging } = require('./debugger');

let latest = new Map(); // file -> list of mistakes from lakerek
let server;

// the place in Settings, or else the Lakerek this computer finds by its name
function exe() {
  const p = vscode.workspace.getConfiguration('lakerek').get('path');
  return p && (!/[\\/]/.test(p) || fs.existsSync(p)) ? p : 'lakerek';
}

// File > New File > New Lakerek file, or a right click on a folder: asks for a name, makes the file and opens it
async function newFile(at) {
  const open = (vscode.workspace.workspaceFolders || [])[0];
  let file;
  const dir = at && at.fsPath ? at.fsPath : open && open.uri.fsPath;
  if (dir) {
    const named = n => (/\.lak$/i.test(n.trim()) ? n.trim() : n.trim() + '.lak');
    const name = await vscode.window.showInputBox({
      title: 'New Lakerek file', prompt: 'What should it be called? It goes in ' + dir, value: 'hello', ignoreFocusOut: true,
      validateInput: n => (!n.trim() ? 'Give it a name' : /[\\/:*?"<>|]/.test(n) ? 'A name can\'t have \\ / : * ? " < > |' : fs.existsSync(path.join(dir, named(n))) ? named(n) + ' is already there. Pick another name' : null),
    });
    if (!name) return;
    file = path.join(dir, named(name));
  } else {
    const picked = await vscode.window.showSaveDialog({ title: 'New Lakerek file', saveLabel: 'Make it', filters: { 'Lakerek program': ['lak'] } });
    if (!picked) return;
    file = picked.fsPath;
  }
  // never write over a program that has something in it
  if (!fs.existsSync(file) || !fs.statSync(file).size) fs.writeFileSync(file, 'print("Hello")\n');
  await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(vscode.Uri.file(file)));
}

function activate(ctx) {
  const diags = vscode.languages.createDiagnosticCollection('lakerek');
  const red = vscode.window.createTextEditorDecorationType({
    backgroundColor: 'rgba(255, 40, 40, 0.28)',
    borderRadius: '2px',
    overviewRulerColor: 'red',
    overviewRulerLane: vscode.OverviewRulerLane.Right,
  });
  const words = vscode.window.createTextEditorDecorationType({}); // what's wrong, in words, after the end of the line
  const timers = new Map();
  const raw = new Map();     // file -> every mistake from the last check
  const said = new Map();    // file -> what the server said last, and about which version of the text
  const wanted = new Set();  // files waiting for the server to answer
  const editing = new Map(); // file -> lines changed since you last finished a line
  let warned = false;

  function paint(editor) {
    if (!editor || editor.document.languageId !== 'lakerek') return;
    const list = latest.get(editor.document.uri.toString()) || [];
    const wrong = list.filter(e => !e.note && e.line <= editor.document.lineCount);
    editor.setDecorations(red, wrong.map(e => ({ range: new vscode.Range(e.line - 1, e.start, e.line - 1, e.end) })));
    // never in the middle of your code, and one for each line
    editor.setDecorations(words, wrong.filter((e, i) => wrong.findIndex(x => x.line === e.line) === i).map(e => {
      const end = editor.document.lineAt(e.line - 1).range.end;
      return {
        range: new vscode.Range(end, end),
        renderOptions: {
          after: {
            contentText: '   ✖ ' + e.message + (e.instead ? '   →  write: ' + e.instead : (e.fix ? '   →  ' + e.fix : '')),
            color: '#ff5555',
            fontStyle: 'italic',
          },
        },
      };
    }));
  }

  // take what the server says about the text as it is now. If it's still looking, take it when it's ready
  function check(doc) {
    if (doc.languageId !== 'lakerek') return;
    const k = doc.uri.toString(), s = said.get(k);
    if (!s || s.version !== doc.version) return wanted.add(k);
    wanted.delete(k);
    raw.set(k, s.list);
    show(doc);
  }
  function heard(uri, version, found) {
    const list = found.map(d => ({ line: d.range.start.line + 1, start: d.range.start.character, end: d.range.end.character, ...d.data }));
    said.set(uri, { version, list });
    const doc = vscode.workspace.textDocuments.find(d => d.uri.toString() === uri);
    // a check nobody waited for: an imported file was saved
    if (doc && (wanted.has(uri) || (!timers.has(uri) && !(editing.get(uri) || new Set()).size))) check(doc);
  }
  server = new Server(exe, heard, text => {
    if (!warned) vscode.window.showErrorMessage(text);
    warned = true;
  });

  // show the mistakes, except on a line you're still typing
  function show(doc) {
    const k = doc.uri.toString();
    const busy = editing.get(k) || new Set();
    const list = (raw.get(k) || []).filter(e => !busy.has(e.line - 1) && !stillWriting(doc, e));
    latest.set(k, list);
    {
      diags.set(doc.uri, list.map(e => {
        let msg = e.message;
        if (e.fix) msg += '\nWhat to do: ' + e.fix;
        if (e.instead) msg += '\nWrite this instead: ' + e.instead;
        const d = new vscode.Diagnostic(new vscode.Range(e.line - 1, e.start, e.line - 1, e.end), (e.note ? 'Worth a look: ' : '') + msg, e.note ? vscode.DiagnosticSeverity.Warning : vscode.DiagnosticSeverity.Error);
        d.source = 'lakerek';
        return d;
      }));
      vscode.window.visibleTextEditors.filter(ed => ed.document === doc).forEach(paint);
    }
  }

  // "This `if` never ends" while you're still writing the lines inside it isn't a mistake yet
  const OPEN = /^This `\w+` never ends\./;
  function stillWriting(doc, e) {
    if (!OPEN.test(e.message)) return false;
    const ed = vscode.window.activeTextEditor;
    if (!ed || ed.document !== doc) return false;
    const at = ed.selection.active.line, top = e.line - 1;
    if (at < top) return false;
    const ind = t => t.match(/^\s*/)[0].length;
    const base = ind(doc.lineAt(top).text);
    let inside = true;
    for (let i = top + 1; i < at; i++) {
      const t = doc.lineAt(i).text;
      if (t.trim() && ind(t) <= base) { inside = false; break; }
    }
    if (inside) return true;
    // or you're writing at the bottom of the file
    for (let i = at + 1; i < doc.lineCount; i++) if (doc.lineAt(i).text.trim()) return false;
    return true;
  }

  // a line you change has no old mistakes any more: they only come back when it's checked again. The ones below it move along
  function forget(k, changes) {
    let list = raw.get(k) || [];
    for (const c of changes) {
      const top = c.range.start.line, end = c.range.end.line, more = c.text.split('\n').length - 1 - (end - top);
      list = list.filter(e => e.line - 1 < top || e.line - 1 > end).map(e => (e.line - 1 > end ? { ...e, line: e.line + more } : e));
    }
    raw.set(k, list);
  }

  const WAIT = 5000; // how long to wait after a finished line before checking
  function soon(doc) {
    const k = doc.uri.toString();
    clearTimeout(timers.get(k));
    timers.set(k, setTimeout(() => { timers.delete(k); check(doc); }, WAIT));
  }
  // a line is finished: stop hiding its mistakes and check 5 seconds later
  function finished(doc) {
    editing.delete(doc.uri.toString());
    soon(doc);
  }

  ctx.subscriptions.push(
    diags,
    ...server.helpers(),
    ...debugging(exe),
    vscode.workspace.onDidOpenTextDocument(doc => { server.open(doc); check(doc); }),
    vscode.workspace.onDidSaveTextDocument(doc => server.save(doc)),
    vscode.workspace.onDidChangeTextDocument(ev => {
      const doc = ev.document;
      if (doc.languageId !== 'lakerek' || !ev.contentChanges.length) return;
      server.change(doc);
      const k = doc.uri.toString();
      forget(k, ev.contentChanges);
      // Enter, or adding/removing whole lines, finishes a line
      if (ev.contentChanges.some(c => c.text.includes('\n') || c.range.start.line !== c.range.end.line)) { finished(doc); return show(doc); }
      // typing inside a line: hide that line's mistake right away and don't check yet
      const busy = editing.get(k) || new Set();
      for (const c of ev.contentChanges) busy.add(c.range.start.line);
      editing.set(k, busy);
      show(doc);
      if (timers.has(k)) soon(doc); // still typing: push a waiting check back
    }),
    // moving the cursor off a line you changed also finishes it
    vscode.window.onDidChangeTextEditorSelection(ev => {
      const doc = ev.textEditor.document;
      if (doc.languageId !== 'lakerek') return;
      if ((raw.get(doc.uri.toString()) || []).some(e => OPEN.test(e.message))) show(doc);
      const busy = editing.get(doc.uri.toString());
      if (!busy || !busy.size) return;
      const lines = new Set(ev.selections.map(x => x.active.line));
      if ([...busy].some(l => !lines.has(l))) finished(doc);
    }),
    vscode.workspace.onDidCloseTextDocument(doc => { const k = doc.uri.toString(); server.close(doc); said.delete(k); wanted.delete(k); diags.delete(doc.uri); latest.delete(k); raw.delete(k); editing.delete(k); clearTimeout(timers.get(k)); timers.delete(k); }),
    vscode.window.onDidChangeActiveTextEditor(paint),
    vscode.commands.registerCommand('lakerek.newFile', newFile),
    ...['run', 'prove', 'fix'].map(what => vscode.commands.registerCommand('lakerek.' + what, async () => {
      const ed = vscode.window.activeTextEditor;
      if (!ed) return;
      await ed.document.save();
      let t = vscode.window.terminals.find(x => x.name === 'Lakerek');
      if (!t) t = vscode.window.createTerminal('Lakerek');
      t.show();
      t.sendText((process.platform === 'win32' ? '& ' : '') + '"' + exe() + '" ' + what + ' "' + ed.document.fileName + '"');
    }))
  );
  vscode.workspace.textDocuments.forEach(check);
}

function deactivate() {
  if (server) server.stop();
}
module.exports = { activate, deactivate };
