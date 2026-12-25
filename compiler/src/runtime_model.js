// ---- model: a 3D model on a page. One hidden graphics-card canvas draws them all, so a page can have many ----
let $m3 = null;
const $glbs = new Map(), $views = new Set();
const $still = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
function $m3start() {
  if ($m3) return $m3.gl ? $m3 : null;
  const cv = document.createElement("canvas"), gl = cv.getContext("webgl2", { alpha: true, antialias: true, premultipliedAlpha: true });
  $m3 = { cv, gl };
  if (!gl) return null;
  const make = (type, src) => { const s = gl.createShader(type); gl.shaderSource(s, "#version 300 es\nprecision highp float;\n" + src); gl.compileShader(s); return s; };
  const prog = (v, f, names) => {
    const p = gl.createProgram();
    gl.attachShader(p, make(gl.VERTEX_SHADER, v)); gl.attachShader(p, make(gl.FRAGMENT_SHADER, f));
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p));
    return [p, Object.fromEntries(names.map(n => [n, gl.getUniformLocation(p, n)]))];
  };
  const SPOT = "uniform vec4 turn; uniform vec4 lens; vec3 around(vec3 p) { p = vec3(p.x * turn.x + p.z * turn.y, p.y, p.z * turn.x - p.x * turn.y); return vec3(p.x, p.y * turn.z - p.z * turn.w, p.z * turn.z + p.y * turn.w); }\n\n";
  $m3.solid = prog("layout(location=0) in vec3 at; layout(location=1) in vec3 face; layout(location=2) in vec3 dye; out vec3 n; out vec3 p; out vec3 d; " + SPOT + "void main() { d = dye; p = around(at); n = around(face); float z = p.z - lens.x; gl_Position = vec4(p.x * lens.y, p.y * lens.z, -z * 1.02 - 0.2, -z); }",
    "in vec3 n; in vec3 p; in vec3 d; uniform vec3 paint; uniform float glow; uniform vec4 lens; out vec4 o; void main() { if (glow > 0.5) { o = vec4(d, 1); return; } vec3 f = normalize(n), v = normalize(vec3(0, 0, lens.x) - p); if (dot(f, v) < 0.0) f = -f;" +
    " vec3 l = normalize(vec3(-0.5, 0.9, 0.75)); float a = max(dot(f, l), 0.0), b = max(dot(f, normalize(vec3(0.9, 0.1, 0.35))), 0.0);" +
    " vec3 c = paint * pow(d, vec3(2.2)) * (mix(vec3(0.20, 0.17, 0.17), vec3(0.42, 0.42, 0.46), f.y * 0.5 + 0.5) + a * vec3(0.98, 0.94, 0.88) + b * vec3(0.16, 0.18, 0.24));" +
    " c += pow(max(dot(f, normalize(l + v)), 0.0), 36.0) * 0.16 + pow(1.0 - max(dot(f, v), 0.0), 3.0) * 0.06; o = vec4(pow(min(c, vec3(1)), vec3(0.4545)), 1); }", ["turn", "lens", "paint", "glow"]);
  $m3.shade = prog("layout(location=0) in vec3 at; out vec2 s; uniform float low; uniform float wide; " + SPOT + "void main() { s = at.xz; vec3 p = around(vec3(at.x * wide, low, at.z * wide)); float z = p.z - lens.x; gl_Position = vec4(p.x * lens.y, p.y * lens.z, -z * 1.02 - 0.2, -z); }",
    "in vec2 s; out vec4 o; void main() { float a = 1.0 - smoothstep(0.1, 1.0, length(s)); o = vec4(0, 0, 0, a * a * 0.34); }", ["turn", "lens", "low", "wide"]);
  $m3.floor = $m3mesh([{ at: new Float32Array([-1, 0, -1, 1, 0, -1, 1, 0, 1, -1, 0, -1, 1, 0, 1, -1, 0, 1]), face: new Float32Array(18), paint: [0, 0, 0] }])[0];
  return $m3;
}
function $m3mesh(parts) {
  const gl = $m3.gl;
  return parts.map(p => {
    const vao = gl.createVertexArray();
    gl.bindVertexArray(vao);
    [p.at, p.face, ...(p.dye ? [p.dye] : [])].forEach((d, i) => { gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ARRAY_BUFFER, d, gl.STATIC_DRAW); gl.enableVertexAttribArray(i); gl.vertexAttribPointer(i, 3, gl.FLOAT, false, 0, 0); });
    if (p.order) { gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, p.order, gl.STATIC_DRAW); }
    gl.bindVertexArray(null);
    return { vao, n: p.order ? p.order.length : p.at.length / 3, wide: !!p.order, paint: p.paint };
  });
}
// puts the middle of the model at 0 and makes it 2 across, whatever size it was made in
function $m3fit(parts) {
  const lo = [1e30, 1e30, 1e30], hi = [-1e30, -1e30, -1e30];
  for (const p of parts) for (let i = 0; i < p.at.length; i++) { const k = i % 3, x = p.at[i]; if (x < lo[k]) lo[k] = x; if (x > hi[k]) hi[k] = x; }
  const size = Math.hypot(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]) / 2 || 1;
  for (const p of parts) for (let i = 0; i < p.at.length; i++) { const k = i % 3; p.at[i] = (p.at[i] - (lo[k] + hi[k]) / 2) / size; }
  return { parts: $m3mesh(parts), low: (lo[1] - hi[1]) / 2 / size, wide: Math.max(hi[0] - lo[0], hi[2] - lo[2]) / 2 / size * 1.35 };
}
// a .glb file: its shapes, where each one goes, and its colours
function $glbRead(buf) {
  const v = new DataView(buf);
  if (buf.byteLength < 20 || v.getUint32(0, true) !== 0x46546C67) throw new Error("it isn't a .glb file");
  const n = v.getUint32(12, true), j = JSON.parse(new TextDecoder().decode(new Uint8Array(buf, 20, n))), bin = 28 + n;
  if ((j.extensionsRequired || []).length) throw new Error("it's squashed in a way I can't open (" + j.extensionsRequired.join(", ") + ")");
  const KIND = { 5121: Uint8Array, 5123: Uint16Array, 5125: Uint32Array, 5126: Float32Array }, WIDE = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4 };
  const read = i => {
    const a = j.accessors[i], b = j.bufferViews[a.bufferView], T = KIND[a.componentType], w = WIDE[a.type], size = T.BYTES_PER_ELEMENT, step = b.byteStride || w * size;
    const at = bin + (b.byteOffset || 0) + (a.byteOffset || 0);
    if (step === w * size) return new T(buf.slice(at, at + a.count * step));
    const out = new T(a.count * w);
    for (let k = 0; k < a.count; k++) out.set(new T(buf.slice(at + k * step, at + k * step + w * size)), k * w);
    return out;
  };
  const parts = [], ONE = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
  const times = (a, b) => { const o = []; for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) o[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3]; return o; };
  const own = o => {
    if (o.matrix) return o.matrix;
    const [x, y, z, w] = o.rotation || [0, 0, 0, 1], s = o.scale || [1, 1, 1], t = o.translation || [0, 0, 0];
    return [(1 - 2 * (y * y + z * z)) * s[0], 2 * (x * y + z * w) * s[0], 2 * (x * z - y * w) * s[0], 0, 2 * (x * y - z * w) * s[1], (1 - 2 * (x * x + z * z)) * s[1], 2 * (y * z + x * w) * s[1], 0,
      2 * (x * z + y * w) * s[2], 2 * (y * z - x * w) * s[2], (1 - 2 * (x * x + y * y)) * s[2], 0, t[0], t[1], t[2], 1];
  };
  const walk = (i, up, deep) => {
    const o = j.nodes[i], m = times(up, own(o));
    if (o.mesh !== undefined) for (const p of j.meshes[o.mesh].primitives) {
      if ((p.mode === undefined ? 4 : p.mode) !== 4 || p.attributes.POSITION === undefined) continue;
      const at = Float32Array.from(read(p.attributes.POSITION)), order = p.indices === undefined ? null : Uint32Array.from(read(p.indices));
      for (let k = 0; k < at.length; k += 3) { const x = at[k], y = at[k + 1], z = at[k + 2]; for (let r = 0; r < 3; r++) at[k + r] = m[r] * x + m[4 + r] * y + m[8 + r] * z + m[12 + r]; }
      let face;
      if (p.attributes.NORMAL === undefined) face = null;
      else {
        face = Float32Array.from(read(p.attributes.NORMAL));
        const s = [0, 4, 8].map(c => m[c] ** 2 + m[c + 1] ** 2 + m[c + 2] ** 2 || 1);
        for (let k = 0; k < face.length; k += 3) { const x = face[k] / s[0], y = face[k + 1] / s[1], z = face[k + 2] / s[2]; for (let r = 0; r < 3; r++) face[k + r] = m[r] * x + m[4 + r] * y + m[8 + r] * z; }
      }
      const mat = p.material === undefined ? {} : j.materials[p.material], c = (mat.pbrMetallicRoughness || {}).baseColorFactor || [0.8, 0.8, 0.8];
      if (face) parts.push({ at, face, order, paint: c.slice(0, 3) });
      else { const flat = order ? Float32Array.from([...order].flatMap(q => [at[q * 3], at[q * 3 + 1], at[q * 3 + 2]])) : at; parts.push({ at: flat, face: $facing(flat), paint: c.slice(0, 3) }); }
    }
    if (deep < 64) for (const k of o.children || []) walk(k, m, deep + 1);
  };
  for (const i of (j.scenes ? j.scenes[j.scene || 0].nodes : j.nodes.map((_, i) => i))) walk(i, ONE, 0);
  if (!parts.length) throw new Error("there are no shapes in it");
  return parts;
}
// which way each corner of a list of triangles faces: smooth over gentle bends, sharp over hard edges
function $facing(at) {
  const n = new Float32Array(at.length), same = new Map(), sides = [];
  for (let i = 0; i + 8 < at.length; i += 9) {
    const a = [at[i + 3] - at[i], at[i + 4] - at[i + 1], at[i + 5] - at[i + 2]], b = [at[i + 6] - at[i], at[i + 7] - at[i + 1], at[i + 8] - at[i + 2]];
    const c = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]], l = Math.hypot(...c) || 1;
    c[0] /= l; c[1] /= l; c[2] /= l;
    sides.push(c);
    for (let k = 0; k < 3; k++) { const key = [0, 1, 2].map(r => Math.round(at[i + k * 3 + r] * 1e4)).join(); if (!same.has(key)) same.set(key, []); same.get(key).push(i / 9, i + k * 3); }
  }
  for (const s of same.values()) for (let x = 0; x < s.length; x += 2) {
    const me = sides[s[x]], to = s[x + 1];
    for (let y = 0; y < s.length; y += 2) { const o = sides[s[y]]; if (o[0] * me[0] + o[1] * me[1] + o[2] * me[2] > 0.7) for (let r = 0; r < 3; r++) n[to + r] += o[r]; }
  }
  return n;
}
function $modelMake(el) {
  const cv = document.createElement("canvas"), note = document.createElement("span"), s = el.$m = { cv, note, turn: -0.6, tilt: 0.32, speed: 0, seen: false, held: false, model: null, fresh: true, paint: null };
  cv.tabIndex = 0; cv.setAttribute("role", "img"); note.className = "note";
  el.append(cv, note);
  cv.addEventListener("pointerdown", e => { s.held = true; s.x = e.clientX; s.y = e.clientY; cv.setPointerCapture(e.pointerId); });
  cv.addEventListener("pointermove", e => { if (!s.held) return; s.turn += (e.clientX - s.x) * 0.011; s.tilt = Math.min(1.3, Math.max(-0.5, s.tilt + (e.clientY - s.y) * 0.008)); s.speed = 0; s.x = e.clientX; s.y = e.clientY; s.touched = performance.now(); s.fresh = true; $m3go(); });
  const drop = () => { s.held = false; };
  cv.addEventListener("pointerup", drop); cv.addEventListener("pointercancel", drop);
  // after a click on it, the wheel (or + and -) goes closer
  const near = by => { s.near = Math.min(4, Math.max(0.6, (s.near || 1) * by)); s.fresh = true; $m3go(); };
  cv.addEventListener("wheel", e => { if (document.activeElement !== cv) return; e.preventDefault(); near(Math.exp(-e.deltaY * 0.0012)); }, { passive: false });
  cv.addEventListener("pointerleave", () => { if (!s.held) cv.blur(); });
  cv.addEventListener("keydown", e => {
    if (e.key === "+" || e.key === "=" || e.key === "-") return near(e.key === "-" ? 0.85 : 1.18);
    const k = { ArrowLeft: [-0.2, 0], ArrowRight: [0.2, 0], ArrowUp: [0, -0.12], ArrowDown: [0, 0.12] }[e.key];
    if (!k) return;
    e.preventDefault(); s.turn += k[0]; s.tilt = Math.min(1.3, Math.max(-0.5, s.tilt + k[1])); s.touched = performance.now(); s.fresh = true; $m3go();
  });
  $views.add(el);
  s.watch = new IntersectionObserver(es => { s.seen = es[es.length - 1].isIntersecting; s.fresh = true; if (s.seen) { if (s.load) { const f = s.load; s.load = null; f(); } $m3go(); } }, { rootMargin: "120px" });
  s.watch.observe(cv);
  new ResizeObserver(() => { s.fresh = true; $m3go(); }).observe(cv);
}
function $modelShow(el, p) {
  const s = el.$m, want = p.pts || p.src;
  $set(s.cv, "ariaLabel", p.text || "3D model");
  const c = p.paint ? $paint(p.paint) : null;
  if (String(c) !== String(s.paint)) { s.paint = c; s.fresh = true; }
  if (s.glow !== !!p.glow) { s.glow = !!p.glow; s.fresh = true; }
  // something with its own colours is a picture: it faces you and stays still
  if (p.dye && !s.stand) { s.stand = true; s.turn = -0.13; s.tilt = 0.08; }
  if (want !== s.want || p.dye !== s.dye || (p.pts && p.pts.length !== s.size)) {
    s.want = want; s.dye = p.dye; s.size = p.pts ? p.pts.length : 0;
    $set(s.note, "textContent", "");
    const done = m => { if (s.want === want) { s.model = m; s.fresh = true; $m3go(); } };
    const fail = why => { if (s.want === want) { s.model = null; s.fresh = true; $set(s.note, "textContent", "This 3D model can't be shown: " + why + "."); $m3go(); } };
    if (!$m3start()) return fail("this browser has no 3D");
    if (p.pts) {
      if (p.pts.length < 9 || p.pts.length % 9) die(p.line, "A shape needs 9 numbers for each triangle, but this list has " + p.pts.length + ".", "each corner is across, up, forward, and a triangle has 3 corners.");
      const at = Float32Array.from(p.pts);
      if (p.dye && p.dye.length !== p.pts.length) die(p.line, "The colours of a shape are 3 numbers for each corner: " + p.pts.length + ", but this list has " + p.dye.length + ".", "each one goes from 0 to 1: red, green, blue.");
      done($m3fit([{ at, face: $facing(at), paint: p.dye ? [1, 1, 1] : [0.8, 0.45, 0.2], dye: p.dye && Float32Array.from(p.dye) }]));
    } else {
      s.load = () => {
        if (!$glbs.has(p.src)) $glbs.set(p.src, fetch(p.src).then(r => { if (!r.ok) throw new Error("I couldn't find " + p.src); return r.arrayBuffer(); }).then(b => $m3fit($glbRead(b))));
        $glbs.get(p.src).then(done, e => { $glbs.delete(p.src); fail(e.message); });
      };
      if (s.seen) { const f = s.load; s.load = null; f(); }
    }
  }
  $m3go();
}
// model shape "A knot" "#ff6b00" wires: only the lines of a shape, slowly tumbling. Drag to turn it.
// It's drawn with a plain pen (no graphics card needed), so it never holds up the page
function $wireMake(el) {
  const cv = document.createElement("canvas"), s = el.$w = { cv, x: 0, y: -0.55, toX: 0.12, toY: -0.55, spin: 0, push: 0, t: 0, held: false, seen: false, going: false, touched: -1e9 };
  cv.setAttribute("role", "img"); cv.style.touchAction = "pan-y"; el.append(cv);
  cv.addEventListener("pointerdown", e => { s.held = true; s.push = 0; s.px = e.clientX; s.py = e.clientY; s.touched = performance.now(); cv.setPointerCapture(e.pointerId); });
  cv.addEventListener("pointermove", e => {
    if (!s.held) return;
    s.push = (e.clientX - s.px) * 0.0075; s.toY += s.push; s.toX = Math.max(-0.9, Math.min(0.9, s.toX + (e.clientY - s.py) * 0.005));
    s.px = e.clientX; s.py = e.clientY; s.touched = performance.now(); $wireGo(s);
  });
  const drop = () => { s.held = false; s.touched = performance.now(); };
  cv.addEventListener("pointerup", drop); cv.addEventListener("pointercancel", drop);
  new IntersectionObserver(l => { s.seen = l[l.length - 1].isIntersecting; $wireGo(s); }).observe(cv);
  new ResizeObserver(() => $wireGo(s)).observe(cv);
}
function $wireShow(el, p) {
  const s = el.$w;
  $set(s.cv, "ariaLabel", p.text || "3D shape");
  s.ink = p.paint && COLS[p.paint.toLowerCase()] ? "rgb(" + COLS[p.paint.toLowerCase()].join(",") + ")" : p.paint || "#fff";
  s.glow = !!p.glow;
  if (s.want === p.pts) return $wireGo(s);
  s.want = p.pts;
  if (p.pts.length < 9 || p.pts.length % 9) die(p.line, "A shape needs 9 numbers for each triangle, but this list has " + p.pts.length + ".", "each corner is across, up, forward, and a triangle has 3 corners");
  // every corner and every line once, however many triangles share it
  const at = new Map(), spots = [], lines = new Set(), three = [];
  for (let i = 0; i < p.pts.length; i += 3) {
    const k = p.pts.slice(i, i + 3).map(n => n.toFixed(4)).join();
    if (!at.has(k)) { at.set(k, spots.length / 3); spots.push(p.pts[i], p.pts[i + 1], p.pts[i + 2]); }
    three[i / 3 % 3] = at.get(k);
    if (i % 9 === 6) for (const [a, b] of [[0, 1], [1, 2], [2, 0]]) { const m = Math.min(three[a], three[b]), n = Math.max(three[a], three[b]); if (m !== n) lines.add(m * 1e6 + n); }
  }
  s.spots = Float32Array.from(spots); s.lines = Uint32Array.from([...lines].flatMap(n => [Math.floor(n / 1e6), n % 1e6]));
  s.flat = new Float32Array(spots.length / 3 * 2);
  let far = 0;
  for (let i = 0; i < spots.length; i += 3) far = Math.max(far, Math.hypot(spots[i], spots[i + 1], spots[i + 2]));
  s.far = far * 3.2 || 1;
  $wireGo(s);
}
function $wireGo(s) {
  if (s.going || !s.seen || !s.spots) return;
  s.going = true; s.last = 0;
  requestAnimationFrame(function step(now) {
    if (!s.seen || !s.cv.isConnected) { s.going = false; return; }
    const dt = s.last ? Math.min((now - s.last) / 1000, 0.05) : 0, still = $still();
    s.last = now;
    if (!still) {
      s.t += dt;
      if (!s.held) { s.push *= 0.94; s.toY += s.push; if (performance.now() - s.touched > 2600) s.toY += dt * 0.22; }
      s.spin += dt * 0.12;
    }
    s.y += (s.toY - s.y) * (still ? 1 : 0.09); s.x += (s.toX - s.x) * (still ? 1 : 0.09);
    $wireDraw(s);
    if (still) s.going = false; else requestAnimationFrame(step);
  });
}
function $wireDraw(s) {
  const cv = s.cv, sharp = Math.min(devicePixelRatio || 1, 1.75), w = Math.floor(cv.clientWidth * sharp), h = Math.floor(cv.clientHeight * sharp);
  if (!w || !h) return;
  if (cv.width !== w || cv.height !== h) { cv.width = w; cv.height = h; }
  const pen = cv.getContext("2d"), near = 2.904 * h / 2, up = Math.sin(s.t * 0.8) * 0.013 * s.far, z0 = s.far;
  pen.clearRect(0, 0, w, h);
  if (s.glow) {
    const r = 0.3026 * s.far * near / z0, y = h / 2 - up * near / z0, g = pen.createRadialGradient(w / 2, y, 0, w / 2, y, r);
    g.addColorStop(0, "rgba(255,106,30,.85)"); g.addColorStop(0.28, "rgba(255,85,0,.32)"); g.addColorStop(0.65, "rgba(255,85,0,.07)"); g.addColorStop(1, "rgba(255,85,0,0)");
    pen.globalAlpha = 0.3 + 0.06 * Math.sin(s.t * 1.1); pen.fillStyle = g; pen.fillRect(0, 0, w, h);
  }
  const a = Math.cos(s.x), b = Math.sin(s.x), c = Math.cos(s.y), d = Math.sin(s.y), e = Math.cos(s.spin), f = Math.sin(s.spin), P = s.spots, F = s.flat, L = s.lines;
  for (let i = 0, j = 0; i < P.length; i += 3, j += 2) {
    const X = P[i], Y = P[i + 1], Z = P[i + 2];
    const k = near / (z0 - ((b * f - a * e * d) * X + (b * e + a * f * d) * Y + a * c * Z));
    F[j] = w / 2 + (c * e * X - c * f * Y + d * Z) * k;
    F[j + 1] = h / 2 - ((a * f + b * e * d) * X + (a * e - b * f * d) * Y - b * c * Z + up) * k;
  }
  pen.globalAlpha = 0.96; pen.strokeStyle = s.ink; pen.lineWidth = 1;
  pen.beginPath();
  for (let i = 0; i < L.length; i += 2) { pen.moveTo(F[L[i] * 2], F[L[i] * 2 + 1]); pen.lineTo(F[L[i + 1] * 2], F[L[i + 1] * 2 + 1]); }
  pen.stroke();
  pen.globalAlpha = 1;
}
// "orange" or "#ff8800", as the graphics card wants it
function $paint(t) {
  const c = COLS[t.toLowerCase()] || (/^#[0-9a-f]{6}$/i.test(t) ? [1, 3, 5].map(i => parseInt(t.slice(i, i + 2), 16)) : null);
  return c && c.map(x => Math.pow(Math.max(x, 8) / 255, 2.2));
}
let $m3on = false, $m3t = 0;
function $m3go() { if (!$m3on) { $m3on = true; $m3t = 0; requestAnimationFrame($m3tick); } }
function $m3tick(t) {
  const dt = $m3t ? Math.min((t - $m3t) / 1000, 0.05) : 0;
  $m3t = t;
  let more = false;
  for (const el of $views) {
    const s = el.$m;
    if (!el.isConnected) { s.watch.disconnect(); $views.delete(el); continue; }
    if (!s.seen) continue;
    if (s.model && !s.stand && !$still()) {
      const rest = s.held || (s.touched && performance.now() - s.touched < 2500);
      s.speed += ((rest ? 0 : 0.5) - s.speed) * Math.min(1, dt * 3);
      if (!s.held) { s.turn += s.speed * dt; s.fresh = true; }
      more = true;
    }
    if (s.fresh) { s.fresh = false; $m3draw(s); }
  }
  if (more) requestAnimationFrame($m3tick); else $m3on = false;
}
function $m3draw(s) {
  const cv = s.cv, sharp = Math.min(devicePixelRatio || 1, 2), w = Math.round(cv.clientWidth * sharp), h = Math.round(cv.clientHeight * sharp);
  if (!w || !h) return;
  if (cv.width !== w || cv.height !== h) { cv.width = w; cv.height = h; }
  const pen = cv.getContext("2d");
  pen.clearRect(0, 0, w, h);
  if (!s.model || !$m3 || !$m3.gl) return;
  const { gl } = $m3, big = $m3.cv;
  if (big.width < w || big.height < h) { big.width = Math.max(big.width, w); big.height = Math.max(big.height, h); }
  gl.viewport(0, big.height - h, w, h);
  gl.enable(gl.SCISSOR_TEST); gl.scissor(0, big.height - h, w, h);
  gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
  const turn = [Math.cos(s.turn), Math.sin(s.turn), Math.cos(s.tilt), Math.sin(s.tilt)], z = 3.4, f = Math.min(1, w / h);
  const lens = [f < 1 ? z / f * 0.98 : z, 3.1 * h / w * (s.near || 1), 3.1 * (s.near || 1), 0];
  const use = ([p, u]) => { gl.useProgram(p); gl.uniform4fv(u.turn, turn); gl.uniform4fv(u.lens, lens); return u; };
  const draw = m => { gl.bindVertexArray(m.vao); if (m.wide) gl.drawElements(gl.TRIANGLES, m.n, gl.UNSIGNED_INT, 0); else gl.drawArrays(gl.TRIANGLES, 0, m.n); };
  gl.enable(gl.DEPTH_TEST); gl.disable(gl.BLEND);
  const u = use($m3.solid);
  gl.vertexAttrib3f(2, 1, 1, 1);
  gl.uniform1f(u.glow, s.glow ? 1 : 0);
  for (const m of s.model.parts) { gl.uniform3fv(u.paint, s.paint || m.paint); draw(m); }
  if (turn[3] > 0) {
    gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA); gl.depthMask(false);
    const q = use($m3.shade); gl.uniform1f(q.low, s.model.low - 0.004); gl.uniform1f(q.wide, s.model.wide); draw($m3.floor);
    gl.depthMask(true);
  }
  gl.bindVertexArray(null);
  pen.drawImage(big, 0, 0, w, h, 0, 0, w, h);
}
// app "Cubicraft" "icon.png": people can put the page on their phone or desktop like any other app
function $appSetup(p) {
  if (!/^https?:$/.test(location.protocol) || document.querySelector("link[rel=manifest]")) return;
  const add = (tag, o) => document.head.appendChild(Object.assign(document.createElement(tag), o));
  add("link", { rel: "manifest", href: p.file + ".webmanifest" }); add("link", { rel: "apple-touch-icon", href: p.icon });
  if (navigator.serviceWorker) navigator.serviceWorker.register(p.file + ".app.js").catch(() => { });
}
