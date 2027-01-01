// tells the playground what the program shows, so lessons know when they're done
(() => {
  try { localStorage.length; } catch (e) {
    const m = new Map();
    Object.defineProperty(window, "localStorage", { value: { getItem: k => m.has(k) ? m.get(k) : null, setItem: (k, v) => void m.set(k, String(v)), removeItem: k => void m.delete(k), key: i => [...m.keys()][i] ?? null, get length() { return m.size; } } });
  }
  let t = 0;
  const tell = () => { t = 0; const o = document.getElementById("out"), c = document.getElementById("lak-canvas"); parent.postMessage({ out: (o ? o.textContent : "") + "\n" + (document.getElementById("page")?.innerText || ""), canvas: !!c && !c.hidden, err: !!document.querySelector("#out .err") }, "*"); };
  new MutationObserver(() => { t ||= setTimeout(tell, 60); }).observe(document, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ["hidden"] });
  addEventListener("load", () => setTimeout(tell, 100));
  // Ctrl + Enter and Ctrl + S belong to the playground, not the page behind it
  addEventListener("keydown", e => { if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") e.preventDefault(); });
})();
// the Watch button: what every variable holds before each line runs
window.$see = (() => {
  const steps = [], MOST = 3000;
  let sent = 0, t = 0, out = "", full = false;
  const say = v => { let s; try { s = typeof v === "string" ? JSON.stringify(v) : show1(v); } catch (e) { s = "..."; } return s.length > 160 ? s.slice(0, 157) + "..." : s; };
  const send = () => { t = 0; parent.postMessage({ seen: steps.slice(sent), full }, "*"); sent = steps.length; };
  return (line, g, own) => {
    if (steps.length >= MOST) { if (!full) { full = true; t ||= setTimeout(send, 60); } return; }
    const v = {};
    // names with these shapes are the compiler's own
    for (const k of Object.keys(g)) if (k.startsWith("v_") && g[k] !== undefined && !/^v_(lw_|\w+__\d|(pairs|row|else|try_ok|list)_\d+$)/.test(k)) v[k.slice(2).replace(/_u1c0\w*$/, "")] = say(g[k]);
    flushOut();
    const now = $outEl.textContent.slice(-1500), step = { line, v };
    if (own.length) step.own = own.map(([n, x]) => [n.replace(/\u01c0.*$/, ""), x]);
    if (now !== out) step.out = out = now;
    steps.push(step);
    t ||= setTimeout(send, 60);
  };
})();
