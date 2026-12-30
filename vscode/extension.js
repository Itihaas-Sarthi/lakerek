// Lakerek for VS Code: checks your program 5 seconds after you finish a line and paints mistakes red.
const vscode = require('vscode');
const cp = require('child_process');

let latest = new Map(); // file -> list of mistakes from lakerek

function activate(ctx) {
  const diags = vscode.languages.createDiagnosticCollection('lakerek');
  const red = vscode.window.createTextEditorDecorationType({
    backgroundColor: 'rgba(255, 40, 40, 0.28)',
    borderRadius: '2px',
    overviewRulerColor: 'red',
    overviewRulerLane: vscode.OverviewRulerLane.Right,
  });
  const timers = new Map();
  const raw = new Map();     // file -> every mistake from the last check
  const editing = new Map(); // file -> lines changed since you last finished a line
  let warned = false;

  function paint(editor) {
    if (!editor || editor.document.languageId !== 'lakerek') return;
    const list = latest.get(editor.document.uri.toString()) || [];
    editor.setDecorations(red, list.filter(e => !e.note).map(e => ({
      range: new vscode.Range(e.line - 1, e.start, e.line - 1, e.end),
      renderOptions: {
        after: {
          contentText: '   ✖ ' + e.message + (e.instead ? '   →  write: ' + e.instead : (e.fix ? '   →  ' + e.fix : '')),
          color: '#ff5555',
          fontStyle: 'italic',
        },
      },
    })));
  }

  function check(doc) {
    if (doc.languageId !== 'lakerek') return;
    const exe = vscode.workspace.getConfiguration('lakerek').get('path') || 'lakerek';
    const p = cp.spawn(exe, ['check', '--json', '--outline', '-'], { windowsHide: true, cwd: require('path').dirname(doc.fileName) || undefined });
    let out = '';
    p.stdout.on('data', d => (out += d));
    p.on('error', () => {
      if (!warned) {
        warned = true;
        vscode.window.showErrorMessage('Lakerek: I can\'t find lakerek.exe at ' + exe + '. Set "lakerek.path" in Settings.');
      }
    });
    p.on('close', () => {
      let list;
      try {
        const data = JSON.parse(out);
        list = data.mistakes.concat((data.notes || []).map(n => ({ ...n, note: true })));
        if (data.outline) outlines.set(doc.uri.toString(), data.outline);
      } catch (e) { return; }
      raw.set(doc.uri.toString(), list);
      show(doc);
    });
    p.stdin.end(doc.getText());
  }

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

  // ---- editor help: suggestions, hover info, go to definition, outline ----
  const outlines = new Map(); // file -> functions, things, variables from `lakerek check --outline`
  const KEYWORDS = {
    if: 'Runs lines only when something is true.\n\n    if age < 13, print("kid")',
    else: 'The lines to run when the `if` was false.',
    loop: 'Runs lines again and again.\n\n    loop 3\n    loop name in names\n    loop while lives > 0\n    loop        (forever)',
    skip: 'Goes straight on to the next round of the loop.\n\n    skip if age < 18',
    every: 'Does something again and again inside a loop.\n\n    every 2 seconds\n      print("still here")\n    end every',
    swap: 'Two variables trade values.\n\n    swap first, second',
    between: 'Checks a number is in a range, ends included.\n\n    if age between 13 and 19',
    then: 'Picks one of two values.\n\n    size = if big then 10 else 5',
    from: 'Counts between two numbers, both included.\n\n    loop i from 1 to 10\n    loop i from 10 down to 1\n    loop x from 0 to 1 by 0.25',
    down: 'Counts backwards.\n\n    loop i from 10 down to 1',
    by: 'How big each step of a counting loop is.\n\n    loop i from 0 to 100 by 5',
    times: 'How many rounds a loop has. `loop 5 times` is the same as `loop 5`.',
    loopend: 'Leaves the loop.\n\n    loopend if score > 10',
    end: 'Finishes a block: `end if`, `end loop`, `end function`, `end check`, `end try`, `end when`, `end page`.',
    function: 'Makes a function.\n\n    function greet person =\n      print("hey", person)\n    end function',
    return: 'Gives a value back from a function.',
    import: 'Uses a Python library, or your own file or package.\n\n    import math\n    import "maths"',
    add: 'Puts something on the end of a list.\n\n    add "Jo" to names',
    remove: 'Takes something out of a list.\n\n    remove "Jo" from names',
    thing: 'Makes a kind of thing with parts.\n\n    thing player has name, health',
    has: 'Lists the parts of a thing, or checks a dictionary: `if ages has "Sam"`.',
    check: 'Compares one value with lots of answers.\n\n    check day\n    is 1, print("monday")\n    otherwise\n      print("another day")\n    end check',
    is: 'One answer inside `check`.',
    otherwise: 'What `check` does when no answer matched.',
    try: 'Catches a mistake so the program keeps going.\n\n    try\n      age = number(ask("age? "))\n    if it fails\n      print(problem)\n    end try',
    saved: 'Still there the next time the program runs.\n\n    saved best = 0\n\n    if score > best, best = score',
    live: 'Everyone who has the program open shares this value.\n\n    live votes = 0',
    fixed: 'A value that never changes.\n\n    fixed speed = 5',
    pause: 'Stops the program here and shows every variable.',
    start: 'Runs one of your functions in the background, at the same time as the rest.\n\n    start download "a.txt"\n    wait for all',
    test: 'A test block. Run every test with  lakerek test file.lak\n\n    test "doubling works"\n      expect double(4) = 8\n    end test',
    expect: 'Inside a test: this must be true, or the test fails.\n\n    expect double(4) = 8',
    count: 'Which time round the loop it is: 1, 2, 3...',
    item: 'The thing from the list, each time round the loop.',
    problem: 'What went wrong, inside `if it fails`.',
    me: 'The thing a thing-function was used on.\n\n    function player.hit n =\n      me.health = me.health - n',
    needs: 'What must be true before the function is used. Put  import "proof"  at the top.\n\n    needs amount > 0',
    promise: 'What is always true when the function finishes. Lakerek proves it for every input.\n\n    promise result >= 0',
    always: 'Something that is true every time round a loop. It helps the proof.\n\n    always total >= 0',
    shrinks: 'What gets smaller every time, so the loop has to stop.\n\n    shrinks high - low',
    prove: 'Checks that something is always true at this line.\n\n    prove x > 0',
    result: 'In a `promise`: what the function gives back.',
    when: 'Answers one address of your web API.\n\n    when get "/hello/{name}"\n      return "Hello {name}!"\n    end when',
    refuse: 'Says no to a visitor, with a number and the reason.\n\n    refuse 404 "There is no such player"',
    page: 'A web page that redraws itself when your variables change.\n\n    page "Clicker"\n      text "Clicks: {clicks}"\n      button "Click me", clicks += 1\n    end page',
    button: 'A button on a page.\n\n    button "Add one", score += 1',
    checkbox: 'A tick box that changes a true/false variable.\n\n    checkbox done "Finished"',
    slider: 'A slider that changes a number.\n\n    slider size 1 100 "Size"',
    choose: 'Pick one thing from a list.\n\n    choose colour ["red", "blue"] "Colour"',
    chart: 'A bar for each number in a list.\n\n    chart sales months "Sales this year"',
    progress: 'How far along something is.\n\n    progress score 100 "Next level"',
    tabs: 'Buttons to switch between parts of a page.\n\n    tabs where ["Shop", "Cart"]',
    grid: 'As many side by side as fit.\n\n    grid\n      loop names, text item\n    end grid',
    model: 'A 3D model you can turn.\n\n    model "boat.glb" "A little boat" orange',
    theme: 'How the page looks: dark, light or auto, and the colour of its buttons.\n\n    theme "dark" orange',
    app: 'Lets people put the page on their home screen.\n\n    app "My shop" "icon.png"',
    limit: 'At most this many tries from one visitor.\n\n    limit 5, 60      # 5 in 60 seconds',
    stretch: 'Turns a password into a long code on the visitor\'s own device, so the password itself is never sent.\n\n    code = stretch(password, email)',
    give_cookie: 'The visitor\'s browser remembers this for some days.\n\n    give_cookie "visit", ticket, 30',
    row: 'Puts the lines inside it side by side.',
    card: 'Puts the lines inside it in a box.',
    and: 'Both sides must be true.',
    or: 'One side must be true.',
    not: 'Flips true and false.',
    unless: 'The opposite of `if`: runs when something is not true.\n\n    unless tired, print("run")',
    give: 'Adds one more thing to the list this function gives back.\n\n    loop 10\n      if iseven(count), give count\n    end loop',
    choices: 'A fixed set of words. `check` tells you if you forgot one.\n\n    choices mood has happy, sad\n    today_i_am = mood.happy',
    remember: 'A function that keeps its answers, so asking again is instant.\n\n    remember function fib n =\n      if n < 2, return n\n      return fib(n - 1) + fib(n - 2)\n    end function',
    must: 'Stops with your message if something isn\'t true.\n\n    must money > 0, "you need money"',
    'at the end': 'Runs when the function finishes, however it finishes.\n\n    at the end, print("bye")',
    'or else': 'What to use if the first one fails.\n\n    age = number(answer) or else 0',
  };
  // these are only special in some places, so they can still be names
  const SOFT = new Set(['from', 'down', 'by', 'times', 'choices', 'remember', 'must', 'give', 'unless', 'needs', 'promise', 'always', 'shrinks', 'prove', 'result', 'when', 'refuse', 'page', 'button', 'checkbox', 'slider', 'choose', 'row', 'card', 'chart', 'progress', 'tabs', 'grid', 'model', 'theme', 'app', 'limit', 'skip', 'every', 'swap', 'between', 'then']);
  const SNIPPETS = {
    if: 'if ${1:score > 10}\n\t$0\nend if',
    loop: 'loop ${1:3}\n\t$0\nend loop',
    from: 'loop ${1:i} from ${2:1} to ${3:10}\n\t$0\nend loop',
    function: 'function ${1:name} ${2:input} =\n\t$0\nend function',
    every: 'every ${1:2} seconds\n\t$0\nend every',
    try: 'try\n\t$1\nif it fails\n\tprint(problem)\nend try',
    check: 'check ${1:value}\nis ${2:1}, $0\notherwise\n\t\nend check',
    thing: 'thing ${1:player} has ${2:name, health}',
    page: 'page "${1:My page}"\n\ttitle "${1:My page}"\n\t$0\nend page',
    when: 'when get "/${1:hello}"\n\treturn $0\nend when',
    promise: 'promise ${1:result >= 0}',
    test: 'test "${1:what it checks}"\n\texpect $0\nend test',
    choices: 'choices ${1:mood} has ${2:happy, sad}',
    remember: 'remember function ${1:name} ${2:n} =\n\t$0\nend function',
    must: 'must ${1:money > 0}, "${2:you need money}"',
  };
  const K = vscode.CompletionItemKind;
  const lc = s => (s || '').toLowerCase();
  const sig = f => {
    const [a, b] = f.name.split('.');
    return (b ? a + '.' + b + ' ' + f.params.slice(1).join(', ') : a + ' ' + f.params.join(', ')).trim();
  };
  function fnInfo(f) {
    const md = new vscode.MarkdownString();
    md.appendCodeblock('function ' + sig(f), 'lakerek');
    const ins = f.params.map((p, i) => (f.types[i] && p !== 'me' ? '`' + p + '` is ' + f.types[i] : '')).filter(Boolean);
    if (ins.length) md.appendMarkdown(ins.join(', ') + '\n\n');
    if (f.returns && f.returns !== 'nothing') md.appendMarkdown('Gives back ' + f.returns + '\n\n');
    if (f.doc) md.appendMarkdown(f.doc.replace(/\n/g, '  \n'));
    return md;
  }
  function thingInfo(t) {
    const md = new vscode.MarkdownString();
    md.appendCodeblock('thing ' + t.name + ' has ' + t.parts.join(', '), 'lakerek');
    const ps = t.parts.map((p, i) => (t.types[i] ? '`' + p + '` is ' + t.types[i] : '')).filter(Boolean);
    if (ps.length) md.appendMarkdown(ps.join(', ') + '\n\n');
    if (t.doc) md.appendMarkdown(t.doc);
    return md;
  }
  // which thing a name holds: hero -> player (from its kind, "a player"); me -> the thing of the function we're in
  function thingFor(doc, pos, o, word) {
    word = lc(word);
    let name = null;
    if (word === 'me') {
      for (let l = pos.line; l >= 0; l--) {
        const m = doc.lineAt(l).text.match(/^\s*function\s+([A-Za-z_]\w*)\./i);
        if (m) { name = lc(m[1]); break; }
      }
    } else {
      const v = o.variables.find(v => v.name === word);
      if (v && v.type.startsWith('a ')) name = v.type.slice(2);
      else if (o.things.some(t => t.name === word)) name = word; // function player.hit
    }
    return o.things.find(t => t.name === name);
  }
  // what the word at the cursor is: { f } function, { t } thing, { v } variable, { part, t } part, { b } builtin, { k } keyword
  function lookup(doc, pos) {
    const ir = doc.getWordRangeAtPosition(pos, /\b[iI][nN][tT]\.[iI][nN][pP][uU][tT]\b/);
    if (ir) {
      const o = outlines.get(doc.uri.toString());
      const b = o && o.builtins.find(b => b[0] === 'int.input');
      if (b) return { b, o, r: ir };
    }
    const r = doc.getWordRangeAtPosition(pos, /[A-Za-z_]\w*/);
    if (!r) return null;
    const w = lc(doc.getText(r));
    const o = outlines.get(doc.uri.toString());
    const m = doc.lineAt(pos.line).text.slice(0, r.start.character).match(/([A-Za-z_]\w*)\.$/);
    if (m) {
      if (!o) return null;
      const t = thingFor(doc, pos, o, m[1]);
      if (!t) return null;
      const f = o.functions.find(f => f.name === t.name + '.' + w);
      if (f) return { f, o, r };
      const i = t.parts.indexOf(w);
      return i >= 0 ? { part: i, t, o, r } : null;
    }
    if (o) {
      const f = o.functions.find(f => f.name === w);
      if (f) return { f, o, r };
      const t = o.things.find(t => t.name === w);
      if (t) return { t, o, r };
      const v = o.variables.find(v => v.name === w);
      if (v) return { v, o, r };
      const b = o.builtins.find(b => b[0] === w);
      if (b) return { b, o, r };
    }
    if (KEYWORDS[w]) return { k: w, r };
    return null;
  }
  const where = (doc, o, x) => new vscode.Location(x.file === 0 ? doc.uri : vscode.Uri.file(o.files[x.file]), new vscode.Position(x.line - 1, 0));

  ctx.subscriptions.push(
    vscode.languages.registerCompletionItemProvider('lakerek', {
      provideCompletionItems(doc, pos) {
        const o = outlines.get(doc.uri.toString());
        const before = doc.lineAt(pos.line).text.slice(0, pos.character);
        const dot = before.match(/([A-Za-z_]\w*)\.\w*$/);
        if (dot) {
          const t = o && thingFor(doc, pos, o, dot[1]);
          if (!t) return [];
          const items = t.parts.map((p, i) => {
            const it = new vscode.CompletionItem(p, K.Field);
            it.detail = t.types[i] || 'a part of ' + t.name;
            return it;
          });
          o.functions.filter(f => f.name.startsWith(t.name + '.')).forEach(f => {
            const it = new vscode.CompletionItem(f.name.split('.')[1], K.Method);
            it.detail = sig(f);
            it.documentation = fnInfo(f);
            items.push(it);
          });
          return items;
        }
        const items = [];
        for (const k of Object.keys(KEYWORDS)) {
          const it = new vscode.CompletionItem(k, SNIPPETS[k] ? K.Snippet : K.Keyword);
          if (SNIPPETS[k]) it.insertText = new vscode.SnippetString(SNIPPETS[k]);
          // `from` only makes a whole loop at the start of a line. After  loop i  it's just the word
          if (k === 'from') {
            if (/^\s*\w*$/.test(before)) { it.label = 'loop from'; it.filterText = 'loop from'; }
            else { it.insertText = 'from '; it.kind = K.Keyword; }
          }
          it.documentation = new vscode.MarkdownString(KEYWORDS[k]);
          items.push(it);
        }
        if (!o) return items;
        for (const [n, ex] of o.builtins) {
          const it = new vscode.CompletionItem(n, K.Function);
          it.detail = ex;
          items.push(it);
        }
        for (const f of o.functions.filter(f => !f.name.includes('.'))) {
          const it = new vscode.CompletionItem(f.name, K.Function);
          it.detail = sig(f);
          it.documentation = fnInfo(f);
          it.sortText = '0' + f.name;
          items.push(it);
        }
        for (const t of o.things) {
          const it = new vscode.CompletionItem(t.name, K.Class);
          it.detail = 'thing ' + t.name + ' has ' + t.parts.join(', ');
          it.documentation = thingInfo(t);
          it.sortText = '0' + t.name;
          items.push(it);
        }
        for (const v of o.variables) {
          const it = new vscode.CompletionItem(v.name, K.Variable);
          it.detail = v.type;
          it.sortText = '0' + v.name;
          items.push(it);
        }
        return items;
      },
    }, '.'),
    vscode.languages.registerHoverProvider('lakerek', {
      provideHover(doc, pos) {
        const x = lookup(doc, pos);
        if (!x) return null;
        let md;
        if (x.f) md = fnInfo(x.f);
        else if (x.part !== undefined) {
          md = new vscode.MarkdownString();
          md.appendCodeblock(x.t.parts[x.part] + (x.t.types[x.part] ? ': ' + x.t.types[x.part] : ''), 'lakerek');
          md.appendMarkdown('A part of every `' + x.t.name + '`.');
        } else if (x.t) md = thingInfo(x.t);
        else if (x.v) {
          md = new vscode.MarkdownString();
          md.appendCodeblock(x.v.name + (x.v.type ? ': ' + x.v.type : ''), 'lakerek');
          if (x.v.doc) md.appendMarkdown(x.v.doc);
        } else if (x.b) {
          md = new vscode.MarkdownString('Built into Lakerek, like:');
          md.appendCodeblock(x.b[1], 'lakerek');
        } else md = new vscode.MarkdownString(KEYWORDS[x.k]);
        return new vscode.Hover(md, x.r);
      },
    }),
    vscode.languages.registerDefinitionProvider('lakerek', {
      provideDefinition(doc, pos) {
        const x = lookup(doc, pos);
        if (!x || !x.o) return null;
        const it = x.f || x.t || x.v;
        return it ? where(doc, x.o, it) : null;
      },
    }),
    vscode.languages.registerDocumentSymbolProvider('lakerek', {
      provideDocumentSymbols(doc) {
        const o = outlines.get(doc.uri.toString());
        if (!o) return [];
        const S = vscode.SymbolKind;
        const sym = (name, detail, kind, line) => {
          const r = doc.lineAt(Math.min(line - 1, doc.lineCount - 1)).range;
          return new vscode.DocumentSymbol(name, detail, kind, r, r);
        };
        return [
          ...o.things.filter(t => t.file === 0).map(t => sym(t.name, 'thing', S.Class, t.line)),
          ...o.functions.filter(f => f.file === 0).map(f => sym(sig(f), 'function', f.name.includes('.') ? S.Method : S.Function, f.line)),
          ...o.variables.filter(v => v.file === 0).map(v => sym(v.name, v.type, S.Variable, v.line)),
        ];
      },
    })
  );

  // ---- Format Document: `lakerek format -` ----
  function runLakerek(args, input, cwd) {
    return new Promise((resolve, reject) => {
      const exe = vscode.workspace.getConfiguration('lakerek').get('path') || 'lakerek';
      const p = cp.spawn(exe, args, { windowsHide: true, cwd });
      let out = '';
      p.stdout.on('data', d => (out += d));
      p.on('error', reject);
      p.on('close', code => (code === 0 ? resolve(out) : reject(new Error('lakerek ' + args[0] + ' failed'))));
      p.stdin.end(input);
    });
  }

  // ---- F2 rename ----
  // every place `word` is used as a name: not in comments, and in strings only inside {...}
  function spots(text, word) {
    const out = [];
    text.split(/\r?\n/).forEach((l, ln) => {
      let q = null, brace = false;
      for (let i = 0; i < l.length; i++) {
        const ch = l[i];
        if (q && !brace) {
          if (ch === q || (q === '"' && (ch === '“' || ch === '”')) || (q === "'" && (ch === '‘' || ch === '’'))) q = null;
          else if (q === '"' && ch === '{') brace = true;
          continue;
        }
        if (brace && ch === '}') { brace = false; continue; }
        if (!brace) {
          if (ch === '#') break;
          if (ch === '"' || ch === '“' || ch === '”') { q = '"'; continue; }
          if (ch === "'" || ch === '‘' || ch === '’') { q = "'"; continue; }
        }
        if (/[A-Za-z_]/.test(ch) && (i === 0 || !/\w/.test(l[i - 1]))) {
          let j = i;
          while (j < l.length && /\w/.test(l[j])) j++;
          if (l.slice(i, j).toLowerCase() === word) {
            const m = l[i - 1] === '.' ? l.slice(0, i - 1).match(/([A-Za-z_]\w*)$/) : null;
            out.push({ line: ln, start: i, end: j, obj: m ? m[1].toLowerCase() : (l[i - 1] === '.' ? '?' : null) });
          }
          i = j - 1;
        }
      }
    });
    return out;
  }
  // the lines of the function the cursor is in
  function funcRange(doc, line) {
    for (let a = line; a >= 0; a--) {
      const t = doc.lineAt(a).text;
      if (/^\s*(function\b|test\s+")/i.test(t)) {
        if (/^\s*function\b/i.test(t) && !/=\s*(#.*)?$/.test(t)) return [a, a]; // one-line function
        for (let b = a + 1; b < doc.lineCount; b++) if (/^\s*end\s+(function|test)\b/i.test(doc.lineAt(b).text)) return b >= line ? [a, b] : null;
        return null;
      }
      if (a < line && /^\s*end\s+(function|test)\b/i.test(t)) return null;
    }
    return null;
  }
  const isName = w => /^[A-Za-z_]\w*$/.test(w);

  ctx.subscriptions.push(
    vscode.languages.registerDocumentFormattingEditProvider('lakerek', {
      async provideDocumentFormattingEdits(doc) {
        const text = doc.getText();
        const tidy = await runLakerek(['format', '-'], text, require('path').dirname(doc.fileName) || undefined);
        if (!tidy || tidy === text) return [];
        return [vscode.TextEdit.replace(new vscode.Range(0, 0, doc.lineCount, 0), tidy)];
      },
    }),
    vscode.languages.registerRenameProvider('lakerek', {
      prepareRename(doc, pos) {
        const r = doc.getWordRangeAtPosition(pos, /[A-Za-z_]\w*/);
        if (!r) throw new Error('Put the cursor on a name to rename it.');
        const w = lc(doc.getText(r));
        const o = outlines.get(doc.uri.toString());
        if ((KEYWORDS[w] && !SOFT.has(w)) || (o && o.builtins.some(b => b[0] === w))) throw new Error('`' + w + '` is a Lakerek word, so it can\'t be renamed.');
        if (!spots(doc.lineAt(pos.line).text, w).some(s => s.start <= r.start.character && r.start.character <= s.end)) throw new Error('That\'s inside text or a comment, not a name.');
        return r;
      },
      async provideRenameEdits(doc, pos, newName) {
        const r = doc.getWordRangeAtPosition(pos, /[A-Za-z_]\w*/);
        const old = lc(doc.getText(r));
        const nw = newName.trim();
        const o = outlines.get(doc.uri.toString());
        if (!isName(nw)) throw new Error('A name is letters, digits and _ only, and starts with a letter.');
        if ((KEYWORDS[lc(nw)] && !SOFT.has(lc(nw))) || (o && o.builtins.some(b => b[0] === lc(nw)))) throw new Error('`' + nw + '` is a Lakerek word, so it can\'t be a name.');
        if (o && (o.functions.some(f => f.name === lc(nw) || f.name.endsWith('.' + lc(nw))) || o.things.some(t => t.name === lc(nw)) || o.variables.some(v => v.name === lc(nw)))) throw new Error('`' + nw + '` is already used. Pick another name.');
        const x = lookup(doc, pos);
        const edit = new vscode.WorkspaceEdit();
        const add = (uri, list) => list.forEach(s => edit.replace(uri, new vscode.Range(s.line, s.start, s.line, s.end), nw));
        // which files to change: this one, plus the other files it imports (not packages that come with Lakerek)
        const files = [{ uri: doc.uri, text: doc.getText() }];
        if (o) {
          for (const f of o.files.slice(1)) {
            if (/[\\/]packages[\\/]/i.test(f)) continue;
            try { const d = await vscode.workspace.openTextDocument(vscode.Uri.file(f)); files.push({ uri: d.uri, text: d.getText() }); } catch (e) {}
          }
        }
        const fromPackage = it => it && it.file > 0 && /[\\/]packages[\\/]/i.test(o.files[it.file]);
        if (x && (x.f || x.t || x.v) && fromPackage(x.f || x.t || x.v)) throw new Error('`' + old + '` comes from a package, so rename it there.');
        if (x && x.part !== undefined || (x && x.f && x.f.name.includes('.'))) {
          // a part or function of a thing: rename it after a dot, where the thing is that kind (or can't be told)
          const t = x.t || o.things.find(t => t.name === x.f.name.split('.')[0]);
          const others = o.things.filter(k => k !== t && (k.parts.includes(old) || o.functions.some(f => f.name === k.name + '.' + old)));
          for (const f of files) {
            const lines = f.text.split(/\r?\n/);
            const list = spots(f.text, old).filter(s => {
              if (s.obj === null) {
                const l = lines[s.line];
                return new RegExp('^\\s*thing\\s+' + t.name + '\\s+has\\b', 'i').test(l) || new RegExp('^\\s*function\\s+' + t.name + '\\.' + old + '\\b', 'i').test(l);
              }
              if (s.obj === 'me') {
                for (let a = s.line; a >= 0; a--) { const m = lines[a].match(/^\s*function\s+([A-Za-z_]\w*)\./i); if (m) return lc(m[1]) === t.name; if (/^\s*function\b/i.test(lines[a])) return false; }
                return false;
              }
              if (s.obj === t.name) return true;
              const v = o.variables.find(v => v.name === s.obj);
              if (v) return v.type === 'a ' + t.name;
              return others.length === 0; // can't tell what it holds: only safe when no other thing has this name
            });
            add(f.uri, list);
          }
        } else if (x && (x.f || x.t || x.v)) {
          // shared names: everywhere, but not after a dot
          for (const f of files) add(f.uri, spots(f.text, old).filter(s => s.obj === null));
        } else {
          // a function's own input or variable: only inside that function
          const fr = funcRange(doc, pos.line);
          if (!fr) throw new Error('I can\'t tell what `' + old + '` is yet. Save the file and try again.');
          add(doc.uri, spots(doc.getText(), old).filter(s => s.obj === null && s.line >= fr[0] && s.line <= fr[1]));
        }
        return edit;
      },
    })
  );

  ctx.subscriptions.push(
    diags,
    vscode.workspace.onDidOpenTextDocument(check),
    vscode.workspace.onDidChangeTextDocument(ev => {
      const doc = ev.document;
      if (doc.languageId !== 'lakerek' || !ev.contentChanges.length) return;
      const k = doc.uri.toString();
      // Enter, or adding/removing whole lines, finishes a line
      if (ev.contentChanges.some(c => c.text.includes('\n') || c.range.start.line !== c.range.end.line)) return finished(doc);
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
    vscode.workspace.onDidCloseTextDocument(doc => { const k = doc.uri.toString(); diags.delete(doc.uri); latest.delete(k); raw.delete(k); editing.delete(k); clearTimeout(timers.get(k)); timers.delete(k); }),
    vscode.window.onDidChangeActiveTextEditor(paint),
    vscode.languages.registerCodeActionsProvider('lakerek', {
      async provideCodeActions(doc, range) {
        const list = latest.get(doc.uri.toString()) || [];
        const here = list
          .filter(e => e.instead && e.line - 1 >= range.start.line && e.line - 1 <= range.end.line)
          .map(e => {
            const line = doc.lineAt(e.line - 1);
            const indent = line.text.match(/^\s*/)[0];
            const a = new vscode.CodeAction('Write this instead: ' + e.instead, vscode.CodeActionKind.QuickFix);
            a.edit = new vscode.WorkspaceEdit();
            a.edit.replace(doc.uri, line.range, indent + e.instead);
            a.isPreferred = true;
            return a;
          });
        // the whole file at once. Ctrl+Z takes it back
        const wrong = list.filter(e => !e.note);
        if (wrong.length && wrong.some(e => e.line - 1 >= range.start.line && e.line - 1 <= range.end.line)) {
          const text = doc.getText();
          const now = await runLakerek(['fix', '-'], text, require('path').dirname(doc.fileName) || undefined);
          if (now && now !== text && doc.getText() === text) {
            const a = new vscode.CodeAction(wrong.length > 1 ? 'Fix all ' + wrong.length + ' mistakes for me' : 'Fix this mistake for me', vscode.CodeActionKind.QuickFix);
            a.edit = new vscode.WorkspaceEdit();
            a.edit.replace(doc.uri, new vscode.Range(0, 0, doc.lineCount, 0), now);
            here.push(a);
          }
        }
        return here;
      },
    }),
    ...['run', 'prove', 'fix'].map(what => vscode.commands.registerCommand('lakerek.' + what, async () => {
      const ed = vscode.window.activeTextEditor;
      if (!ed) return;
      await ed.document.save();
      const exe = vscode.workspace.getConfiguration('lakerek').get('path') || 'lakerek';
      let t = vscode.window.terminals.find(x => x.name === 'Lakerek');
      if (!t) t = vscode.window.createTerminal('Lakerek');
      t.show();
      t.sendText('& "' + exe + '" ' + what + ' "' + ed.document.fileName + '"');
    }))
  );
  vscode.workspace.textDocuments.forEach(check);
}

function deactivate() {}
module.exports = { activate, deactivate };
