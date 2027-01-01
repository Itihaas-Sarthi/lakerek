// A tiny helper that talks to `lakerek editor` (the language server) for VS Code. No packages needed.
const vscode = require('vscode');
const cp = require('child_process');

class Server {
  // exe() gives the place of Lakerek, onMistakes(uri, version, list) gets the mistakes, sorry(text) tells the person
  constructor(exe, onMistakes, sorry) {
    Object.assign(this, { exe, onMistakes, sorry, id: 0, waiting: new Map(), starts: 0, stopped: false });
    this.begin();
  }
  begin() {
    const began = Date.now();
    this.starts++;
    this.ready = false;
    let left = Buffer.alloc(0);
    const p = (this.p = cp.spawn(this.exe(), ['editor'], { windowsHide: true, cwd: (vscode.workspace.workspaceFolders || [])[0]?.uri.fsPath }));
    p.on('error', () => this.sorry('Lakerek: I can\'t find lakerek at ' + this.exe() + '. Set "lakerek.path" in Settings.'));
    p.stdin.on('error', () => {});
    p.stdout.on('data', d => {
      left = Buffer.concat([left, d]);
      for (;;) {
        const top = left.indexOf('\r\n\r\n');
        const size = top < 0 ? null : /Content-Length: (\d+)/i.exec(left.toString('latin1', 0, top));
        if (!size || left.length < top + 4 + +size[1]) return;
        const m = JSON.parse(left.toString('utf8', top + 4, top + 4 + +size[1]));
        left = left.subarray(top + 4 + +size[1]);
        this.heard(m);
      }
    });
    p.on('close', () => {
      const quick = Date.now() - began < 2000;
      for (const w of this.waiting.values()) w(null);
      this.waiting.clear();
      if (this.stopped || p !== this.p) return;
      if (!this.ready && quick) return this.sorry('Lakerek: this helper needs Lakerek 3.0 or newer. Get the new one, or set "lakerek.path" in Settings.');
      if (this.starts < 6) setTimeout(() => this.stopped || this.begin(), 500); // it stopped by accident: start it again
    });
    const folders = (vscode.workspace.workspaceFolders || []).map(f => ({ uri: f.uri.toString(), name: f.name }));
    const snippets = { textDocument: { completion: { completionItem: { snippetSupport: true } } } };
    this.ask('initialize', { processId: process.pid, rootUri: folders[0] ? folders[0].uri : null, workspaceFolders: folders, capabilities: snippets, initializationOptions: { wait: 250 } }).then(r => {
      if (!r) return;
      this.ready = true;
      this.tell('initialized', {});
      vscode.workspace.textDocuments.forEach(d => this.open(d));
    });
  }
  send(m) {
    const b = Buffer.from(JSON.stringify({ jsonrpc: '2.0', ...m }));
    if (this.p.stdin.writable) this.p.stdin.write(Buffer.concat([Buffer.from('Content-Length: ' + b.length + '\r\n\r\n'), b]));
  }
  tell(method, params) { this.send({ method, params }); }
  // gives back the answer, or null. When Lakerek says no, the reason is thrown if  loud  is true
  ask(method, params, loud) {
    const id = ++this.id;
    return new Promise((yes, no) => {
      this.waiting.set(id, m => (m && m.error && loud ? no(new Error(m.error.message)) : yes(m && !m.error ? m.result : null)));
      this.send({ id, method, params });
    });
  }
  heard(m) {
    if (m.id !== undefined && !m.method) {
      const w = this.waiting.get(m.id);
      this.waiting.delete(m.id);
      if (w) w(m);
    } else if (m.method === 'textDocument/publishDiagnostics') {
      this.onMistakes(m.params.uri, m.params.version, m.params.diagnostics);
    }
  }
  about(doc) { return { textDocument: { uri: doc.uri.toString() } }; }
  open(doc) {
    if (this.ready && doc.languageId === 'lakerek') this.tell('textDocument/didOpen', { textDocument: { uri: doc.uri.toString(), languageId: 'lakerek', version: doc.version, text: doc.getText() } });
  }
  change(doc) { if (this.ready) this.tell('textDocument/didChange', { textDocument: { uri: doc.uri.toString(), version: doc.version }, contentChanges: [{ text: doc.getText() }] }); }
  save(doc) { if (this.ready) this.tell('textDocument/didSave', this.about(doc)); }
  close(doc) { if (this.ready && doc.languageId === 'lakerek') this.tell('textDocument/didClose', this.about(doc)); }
  stop() {
    this.stopped = true;
    this.ask('shutdown', null);
    this.tell('exit');
    const p = this.p;
    setTimeout(() => p.kill(), 1000).unref?.();
  }

  // ---- everything VS Code can ask: suggestions, what a word is, where it's made, renaming, tidying, fixes ----
  helpers() {
    const lang = 'lakerek', L = vscode.languages;
    const at = (doc, pos) => ({ ...this.about(doc), position: { line: pos.line, character: pos.character } });
    const range = r => new vscode.Range(r.start.line, r.start.character, r.end.line, r.end.character);
    const place = l => new vscode.Location(vscode.Uri.parse(l.uri), range(l.range));
    const words = d => (d && d.value !== undefined ? new vscode.MarkdownString(d.value) : d || undefined);
    const edit = w => {
      const e = new vscode.WorkspaceEdit();
      for (const [u, list] of Object.entries((w && w.changes) || {})) for (const x of list) e.replace(vscode.Uri.parse(u), range(x.range), x.newText);
      return e;
    };
    return [
      L.registerCompletionItemProvider(lang, {
        provideCompletionItems: async (doc, pos) => ((await this.ask('textDocument/completion', at(doc, pos))) || []).map(c => {
          const it = new vscode.CompletionItem(c.label, c.kind - 1); // VS Code counts the kinds from 0
          if (c.detail) it.detail = c.detail;
          if (c.documentation) it.documentation = words(c.documentation);
          if (c.sortText) it.sortText = c.sortText;
          if (c.insertText) it.insertText = c.insertTextFormat === 2 ? new vscode.SnippetString(c.insertText) : c.insertText;
          return it;
        }),
      }, '.', '"'),
      L.registerHoverProvider(lang, {
        provideHover: async (doc, pos) => {
          const h = await this.ask('textDocument/hover', at(doc, pos));
          return h ? new vscode.Hover(words(h.contents), range(h.range)) : null;
        },
      }),
      L.registerSignatureHelpProvider(lang, {
        provideSignatureHelp: async (doc, pos) => {
          const h = await this.ask('textDocument/signatureHelp', at(doc, pos));
          if (!h) return null;
          const out = new vscode.SignatureHelp();
          out.signatures = h.signatures.map(s => {
            const i = new vscode.SignatureInformation(s.label, words(s.documentation));
            i.parameters = s.parameters.map(p => new vscode.ParameterInformation(p.label, words(p.documentation)));
            return i;
          });
          out.activeSignature = h.activeSignature;
          out.activeParameter = h.activeParameter;
          return out;
        },
      }, '(', ','),
      L.registerDefinitionProvider(lang, { provideDefinition: async (doc, pos) => { const d = await this.ask('textDocument/definition', at(doc, pos)); return d ? place(d) : null; } }),
      L.registerReferenceProvider(lang, { provideReferences: async (doc, pos) => ((await this.ask('textDocument/references', at(doc, pos))) || []).map(place) }),
      L.registerDocumentHighlightProvider(lang, { provideDocumentHighlights: async (doc, pos) => ((await this.ask('textDocument/documentHighlight', at(doc, pos))) || []).map(x => new vscode.DocumentHighlight(range(x.range))) }),
      L.registerDocumentSymbolProvider(lang, {
        provideDocumentSymbols: async doc => ((await this.ask('textDocument/documentSymbol', this.about(doc))) || []).map(s => new vscode.DocumentSymbol(s.name, s.detail || '', s.kind - 1, range(s.range), range(s.selectionRange))),
      }),
      L.registerWorkspaceSymbolProvider({
        provideWorkspaceSymbols: async query => ((await this.ask('workspace/symbol', { query })) || []).map(s => new vscode.SymbolInformation(s.name, s.kind - 1, s.containerName || '', place(s.location))),
      }),
      L.registerDocumentFormattingEditProvider(lang, {
        provideDocumentFormattingEdits: async doc => ((await this.ask('textDocument/formatting', { ...this.about(doc), options: {} })) || []).map(e => vscode.TextEdit.replace(range(e.range), e.newText)),
      }),
      L.registerRenameProvider(lang, {
        prepareRename: async (doc, pos) => range(await this.ask('textDocument/prepareRename', at(doc, pos), true)),
        provideRenameEdits: async (doc, pos, newName) => edit(await this.ask('textDocument/rename', { ...at(doc, pos), newName }, true)),
      }),
      L.registerCodeActionsProvider(lang, {
        provideCodeActions: async (doc, r, context) => {
          const only = context && context.only ? { only: [context.only.value] } : {};
          return ((await this.ask('textDocument/codeAction', { ...this.about(doc), range: { start: { line: r.start.line, character: r.start.character }, end: { line: r.end.line, character: r.end.character } }, context: { diagnostics: [], ...only } })) || []).map(x => {
            const a = new vscode.CodeAction(x.title, x.kind === 'quickfix' ? vscode.CodeActionKind.QuickFix : vscode.CodeActionKind.SourceFixAll);
            a.edit = edit(x.edit);
            a.isPreferred = !!x.isPreferred;
            return a;
          });
        },
      }, { providedCodeActionKinds: [vscode.CodeActionKind.QuickFix, vscode.CodeActionKind.SourceFixAll] }),
    ];
  }
}
module.exports = { Server };
