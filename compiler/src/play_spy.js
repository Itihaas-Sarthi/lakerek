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
