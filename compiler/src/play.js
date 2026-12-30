const $ = id => document.getElementById(id), code = $("code"), paint = $("paint"), nums = $("nums"), help = $("help");
const KEY = "lakerek-play";
let mistakes = [], notes = [], html = "", at = 0, frame = null, lesson = -1, last = { out: "", canvas: false, err: false }, turn = 0, title = "", saved = "", lessonCode = {}, passed = new Set();
const COLOURS = new Set("red green blue yellow orange purple pink white black gray grey cyan brown darkgreen darkgray darkgrey sky sand".split(" "));
const BLOCKS = /^\s*(loop|if|function|page|row|column|card|button|test|check|try|grid|every)\b/;

// ---- colours ----
const TOKENS = /(#.*$)|("(?:[^"\\]|\\.)*"?|'(?:[^'\\]|\\.)*'?)|(\b\d+(?:\.\d+)?\b)|([A-Za-z_]\w*)|(\s+|[^\sA-Za-z_\d"'#]+)/g;
function kinds(line) { // [text, kind]...
  const out = [];
  for (const m of line.matchAll(TOKENS)) {
    const k = m[1] !== undefined ? "c" : m[2] !== undefined ? "s" : m[3] !== undefined ? "n" : m[4] === undefined ? "" : KEYS.has(m[4].toLowerCase()) ? "w" : WORDS[m[4].toLowerCase()] || COLOURS.has(m[4]) ? "m" : "";
    out.push([m[0], k]);
  }
  return out;
}
Object.setPrototypeOf(WORDS, null);
const KEYS = new Set(WORDS[""].split(" ")); delete WORDS[""];
function draw() {
  const lines = code.value.split("\n"), bad = new Map();
  for (const m of mistakes) if (m.line <= lines.length) bad.set(m.line, m);
  paint.replaceChildren(...lines.map((l, i) => {
    const d = document.createElement("div"), m = bad.get(i + 1);
    let p = 0;
    for (const [t, k] of l ? kinds(l) : [["\u200b", ""]]) {
      // a mistake can start or stop in the middle of a word
      const cuts = m ? [m.start, m.end].filter(c => c > p && c < p + t.length) : [];
      let from = 0;
      for (const c of [...cuts.map(c => c - p), t.length]) {
        const s = document.createElement("span");
        s.textContent = t.slice(from, c);
        s.className = k + (m && p + from >= m.start && p + from < m.end ? " x" : "");
        d.append(s);
        from = c;
      }
      p += t.length;
    }
    return d;
  }));
  nums.textContent = lines.map((_, i) => i + 1).join("\n");
  scrolled();
}
function scrolled() { paint.scrollTop = code.scrollTop; paint.scrollLeft = code.scrollLeft; nums.style.transform = `translateY(${-code.scrollTop}px)`; }

// ---- help under the program ----
const words = (el, s) => s.split("`").forEach((t, i) => { if (i % 2) { const c = document.createElement("code"); c.textContent = t; el.append(c); } else el.append(t); });
function hint() { // the word the cursor is on, and how to finish it
  const here = code.value.slice(0, code.selectionStart), w = /[A-Za-z_]\w*$/.exec(here)?.[0].toLowerCase() || "";
  const rest = /^\w*/.exec(code.value.slice(code.selectionStart))[0].toLowerCase(), all = w + rest;
  if (w && WORDS[all]) return { word: all, like: WORDS[all] };
  if (w.length < 2 || rest || KEYS.has(w) || new RegExp("\\b" + w + "\\b[^]*\\b" + w + "\\b", "i").test(code.value)) return null;
  const more = Object.keys(WORDS).find(x => x.startsWith(w));
  return more ? { word: more, like: WORDS[more], finish: more.slice(w.length) } : null;
}
function tell() {
  help.replaceChildren();
  if (mistakes.length) {
    const ul = document.createElement("ul");
    for (const m of mistakes.slice(0, 6)) {
      const li = document.createElement("li"), a = document.createElement("div"), b = document.createElement("b"), s = document.createElement("span");
      b.textContent = `Line ${m.line}: `; a.append(b); words(a, m.message);
      words(s, m.fix); li.append(a, s);
      if (m.instead !== null) {
        const f = document.createElement("button");
        f.textContent = "Fix it"; f.setAttribute("aria-label", "Fix line " + m.line);
        f.onclick = () => { const ls = code.value.split("\n"); let p = 0; for (let i = 0; i < m.line - 1; i++) p += ls[i].length + 1; put(p, p + ls[m.line - 1].length, /^\s*/.exec(ls[m.line - 1])[0] + m.instead.trim()); };
        li.append(f);
      }
      ul.append(li);
    }
    if (mistakes.length > 1 || mistakes[0].instead === null) {
      const li = document.createElement("li"), s = document.createElement("span"), f = document.createElement("button");
      s.textContent = "Lakerek can fix this for you. Read what it changed, and Ctrl + Z takes it back."; f.textContent = mistakes.length > 1 ? "Fix them all" : "Fix it for me";
      f.onclick = async () => { const was = code.value, t = await post("/fix", was); if (code.value !== was) return; if (t !== was) put(0, was.length, t, 0); else s.textContent = "I couldn't work this one out. Try what it says above."; };
      li.append(s, f); ul.prepend(li);
    }
    help.append(ul);
    return;
  }
  const h = hint();
  if (!h && notes.length) {
    const ul = document.createElement("ul");
    for (const m of notes.slice(0, 4)) {
      const li = document.createElement("li"), a = document.createElement("div"), b = document.createElement("b"), s = document.createElement("span");
      b.textContent = `Worth a look, line ${m.line}: `; a.append(b); words(a, m.message); words(s, m.fix); li.append(a, s); ul.append(li);
    }
    help.append(ul);
  } else if (h) words(help, `\`${h.like}\`` + (h.finish ? `   press Tab to finish \`${h.word}\`` : ""));
  else help.append("No mistakes. ", FILE ? "Press Ctrl + S to save." : "");
}
// changes the text in a way Ctrl+Z can take back
function put(from, to, text, caret) {
  code.focus(); code.setSelectionRange(from, to);
  if (!document.execCommand("insertText", false, text)) { code.setRangeText(text, from, to, "end"); changed(); }
  if (caret !== undefined) code.setSelectionRange(caret, caret);
}

// ---- check it, and run it ----
const post = (what, body) => fetch(what, { method: "POST", body }).then(r => r.ok ? r.text() : Promise.reject(r.status));
async function look(go) {
  const n = ++turn, src = code.value;
  let r;
  try { r = await post("/make", src); } catch (e) {
    if (n !== turn) return;
    help.replaceChildren("The playground has stopped. Start it again with  lakerek play  and reload this page.");
    return;
  }
  if (n !== turn) return;
  const cut = r.indexOf("\n");
  const found = JSON.parse(r.slice(0, cut)); // a note isn't a mistake, only worth a look
  mistakes = found.filter(m => !m.note); notes = found.filter(m => m.note);
  const now = r.slice(cut + 1), same = now === html;
  draw(); tell();
  if (mistakes.length) { last = { out: "", canvas: false, err: true }; score(); return; }
  html = now;
  if (go || !same) start();
}
function start() {
  last = { out: "", canvas: false, err: false };
  $("done").textContent = passed.has(lesson) ? "Done" : "";
  const f = document.createElement("iframe");
  // its own shut-off space: the program can't touch this page or anything else on this computer
  f.sandbox = "allow-scripts allow-pointer-lock allow-popups";
  f.allow = "autoplay; fullscreen; gamepad";
  f.title = "Your program";
  f.srcdoc = html;
  $("right").replaceChildren(f);
  frame = f;
}
addEventListener("message", e => {
  if (!frame || e.source !== frame.contentWindow || typeof e.data !== "object" || !e.data) return;
  if (e.data.out !== undefined) { last = { out: String(e.data.out), canvas: !!e.data.canvas, err: !!e.data.err }; score(); }
});
let timer = 0;
function changed() {
  draw(); tell();
  clearTimeout(timer);
  timer = setTimeout(() => look(false), 350);
  keep();
}
function keep() {
  try { localStorage.setItem(KEY, JSON.stringify({ code: lesson < 0 ? code.value : saved, title: lesson < 0 ? title : "", lesson, lessonCode, passed: [...passed] })); } catch (e) {}
  if (lesson >= 0) lessonCode[lesson] = code.value;
  if (FILE && lesson < 0) $("name").textContent = title + (code.value === FILE.code ? "" : " (not saved)");
}

// ---- typing ----
code.addEventListener("input", changed);
code.addEventListener("scroll", scrolled);
document.addEventListener("selectionchange", () => { if (document.activeElement === code && !mistakes.length) tell(); });
code.addEventListener("keydown", e => {
  const a = code.selectionStart, b = code.selectionEnd, v = code.value, from = v.lastIndexOf("\n", a - 1) + 1;
  if (e.key === "Escape") { at = 1; return; } // Escape, then Tab, leaves the editor
  if (e.key === "Tab" && !at && !e.ctrlKey && !e.altKey) {
    e.preventDefault();
    const h = a === b && !e.shiftKey && !mistakes.length ? hint() : null;
    if (h?.finish) return put(a, b, h.finish);
    if (a !== b || e.shiftKey) {
      const to = v.indexOf("\n", Math.max(a, b - 1)), end = to < 0 ? v.length : to;
      const lines = v.slice(from, end).split("\n").map(l => e.shiftKey ? l.replace(/^ {1,2}/, "") : "  " + l).join("\n");
      put(from, end, lines); code.setSelectionRange(from, from + lines.length);
      return;
    }
    return put(a, b, "  ");
  }
  at = 0;
  if (e.key === "Enter" && !e.ctrlKey && !e.shiftKey && a === b) {
    e.preventDefault();
    const line = v.slice(from, a), pad = /^ */.exec(line)[0], next = v.indexOf("\n", a), rest = v.slice(a, next < 0 ? v.length : next);
    const m = BLOCKS.exec(line), bare = line.replace(/"[^"]*"|\([^)]*\)|\[[^\]]*\]/g, "");
    const opens = m && !rest.trim() && !/,/.test(bare) && !(m[1] === "function" && /=\s*\S/.test(bare));
    if (!opens) return put(a, b, "\n" + (/^\s*(else|is|otherwise)\b/.test(line) && !/,/.test(bare) ? pad + "  " : pad));
    // write the  end loop  too, unless this block already has its lines
    const after = v.slice(next < 0 ? v.length : next + 1).split("\n").find(l => l.trim()) || "", deep = /^ */.exec(after)[0].length;
    const closed = after && (deep > pad.length || (deep === pad.length && /^\s*(end|else)\b/.test(after)));
    put(a, b, "\n" + pad + "  " + (closed ? "" : "\n" + pad + "end " + m[1]), a + 3 + pad.length);
  }
});
addEventListener("keydown", e => {
  if (!(e.ctrlKey || e.metaKey)) return;
  if (e.key === "Enter") { e.preventDefault(); look(true); }
  if (e.key.toLowerCase() === "s") { e.preventDefault(); if (FILE && lesson < 0) save(); else give("lak"); }
});

// ---- the buttons ----
function open(text, name) { code.value = text; title = name; $("name").textContent = name; mistakes = []; code.setSelectionRange(0, 0); code.scrollTop = 0; draw(); tell(); keep(); return look(true); }
async function save() {
  const text = code.value;
  try { await post("/save", text); FILE.code = text; keep(); help.replaceChildren(`Saved ${FILE.name}.`); } catch (e) { help.replaceChildren(`I couldn't save ${FILE.name}. Is it open in another program?`); }
}
function give(kind) {
  if (kind === "html" && mistakes.length) { help.scrollTop = 0; return; }
  const a = document.createElement("a"), base = (lesson >= 0 ? LESSONS[lesson].t : title || "my program").toLowerCase().replace(/\.lak$/, "").replace(/[^a-z0-9]+/g, "_").replace(/^_|_$/g, "") || "program";
  // the page without the bit that talks to the playground
  a.href = URL.createObjectURL(new Blob([kind === "html" ? html.replace(/<script id="spy">[^]*?<\/script>/, "") : code.value], { type: kind === "html" ? "text/html" : "text/plain" }));
  a.download = base + "." + kind;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 5000);
}
$("run").onclick = () => look(true);
$("new").onclick = () => { leave(); open("", "new program"); code.focus(); };
$("tidy").onclick = async () => { const t = await post("/tidy", code.value); if (t !== code.value) { const p = code.selectionStart; put(0, code.value.length, t, Math.min(p, t.length)); } };
$("save").onchange = e => { const k = e.target.value; e.target.value = ""; if (k === "file") save(); else if (k) give(k); };
$("examples").append(...EXAMPLES.map(([n], i) => new Option(n, i)));
$("examples").onchange = e => { const x = EXAMPLES[e.target.value]; e.target.value = ""; if (x) { leave(); open(x[1], x[0]); } };
if (FILE) $("save").add(new Option("Save " + FILE.name, "file"), 1);

// ---- lessons ----
function leave() { lesson = -1; $("lesson").hidden = true; $("learn").textContent = "Lessons"; }
function teach(i) {
  if (lesson < 0) saved = code.value;
  lesson = i;
  const l = LESSONS[i];
  $("lesson").hidden = false; $("learn").textContent = "Close lessons";
  document.querySelector("#lesson h2").textContent = l.t;
  for (const [id, s] of [["say", l.say], ["goal", l.goal]]) { $(id).replaceChildren(); words($(id), s); }
  $("where").textContent = `Lesson ${i + 1} of ${LESSONS.length}`;
  $("back").disabled = i === 0; $("next").disabled = i === LESSONS.length - 1;
  $("done").textContent = passed.has(i) ? "Done" : "";
  $("next").classList.toggle("go", passed.has(i));
  $("lesson").scrollTop = 0;
  open(lessonCode[i] ?? l.code, l.t);
}
function score() {
  if (lesson < 0 || passed.has(lesson)) return;
  if (!last.err && LESSONS[lesson].ok({ code: code.value, ...last })) {
    passed.add(lesson); keep();
    $("done").textContent = lesson === LESSONS.length - 1 ? "Done. That was the last one!" : "That's it!";
    $("next").classList.add("go");
  }
}
$("learn").onclick = () => { if (lesson < 0) { const i = LESSONS.findIndex((_, i) => !passed.has(i)); teach(i < 0 ? 0 : i); } else { leave(); open(saved, FILE ? FILE.name : "my program"); } };
$("next").onclick = () => teach(lesson + 1);
$("back").onclick = () => teach(lesson - 1);
$("answer").onclick = () => put(0, code.value.length, LESSONS[lesson].fix);

// ---- begin where you left off ----
{
  let old = null;
  try { old = JSON.parse(localStorage.getItem(KEY)); } catch (e) {}
  passed = new Set(old?.passed || []); lessonCode = old?.lessonCode || {}; saved = old?.code || "";
  if (FILE) open(FILE.code, FILE.name);
  else if (old && old.lesson < 0) open(old.code, old.title || "my program");
  else teach(old ? Math.min(Math.max(old.lesson, 0), LESSONS.length - 1) : 0);
}
