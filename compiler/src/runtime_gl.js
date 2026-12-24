// ---- 3D on the graphics card (WebGL). Falls back to drawing by hand if there isn't one. ----
const SHAPES = [];
let $spin = [0, 0], $light = null, $fog = null, $gl = null;
function mesh(kind) {
  const v = []; // x y z  nx ny nz  u v
  const tri = (a, b, c) => v.push(...a, ...b, ...c);
  const S = 32;
  const around = i => { const t = i / S * Math.PI * 2; return [Math.cos(t), Math.sin(t)]; };
  if (kind === "cube" || kind === "block") {
    for (let k = 0; k < 6; k++) {
      const ax = k >> 1, s = k % 2 ? -0.5 : 0.5, n = DIRS[k];
      const p = QUAD.map(([a, b]) => { const c = [0, 0, 0]; c[ax] = s; c[(ax + 1) % 3] = a - 0.5; c[(ax + 2) % 3] = b - 0.5; return [...c, ...n, a, b]; });
      tri(p[0], p[1], p[2]); tri(p[0], p[2], p[3]);
    }
  } else if (kind === "ball") {
    const R = 20, at = (i, j) => { const [c, s] = around(j), t = i / R * Math.PI, r = Math.sin(t), p = [r * c, Math.cos(t), r * s]; return [...p, ...p, 0.5, 0.5]; };
    for (let i = 0; i < R; i++) for (let j = 0; j < S; j++) { tri(at(i, j), at(i + 1, j), at(i + 1, j + 1)); tri(at(i, j), at(i + 1, j + 1), at(i, j + 1)); }
  } else {
    const top = kind === "tube" ? 1 : 0;
    for (let j = 0; j < S; j++) {
      const [c, s] = around(j), [c2, s2] = around(j + 1), ny = top ? 0 : 1;
      const l = Math.hypot(1, ny), P = (x, y, z, a, b, d) => [x, y, z, a, b, d, 0.5, 0.5];
      const a = P(c, -0.5, s, c / l, ny / l, s / l), b = P(c2, -0.5, s2, c2 / l, ny / l, s2 / l);
      const d = P(c * top, 0.5, s * top, c / l, ny / l, s / l), e = P(c2 * top, 0.5, s2 * top, c2 / l, ny / l, s2 / l);
      tri(a, b, d); if (top) { tri(b, e, d); tri(P(0, 0.5, 0, 0, 1, 0), P(c, 0.5, s, 0, 1, 0), P(c2, 0.5, s2, 0, 1, 0)); }
      tri(P(0, -0.5, 0, 0, -1, 0), P(c, -0.5, s, 0, -1, 0), P(c2, -0.5, s2, 0, -1, 0));
    }
  }
  return new Float32Array(v);
}
function gl3d() {
  if ($gl) return $gl;
  const no = $gl = { ok: false };
  if (typeof OffscreenCanvas === "undefined" && !document.createElement("canvas").getContext) return no;
  const cv = document.createElement("canvas");
  let gl = null;
  try { gl = cv.getContext("webgl2", { alpha: true, antialias: true, premultipliedAlpha: true, preserveDrawingBuffer: true }); } catch (e) { }
  if (!gl || !gl.createShader || !gl.drawArraysInstanced) return no;
  const part = (type, src) => { const s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s); if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s)); return s; };
  const prog = gl.createProgram();
  gl.attachShader(prog, part(gl.VERTEX_SHADER, `#version 300 es
layout(location=0) in vec3 p; layout(location=1) in vec3 n; layout(location=2) in vec2 uv;
layout(location=3) in vec3 at; layout(location=4) in vec3 size; layout(location=5) in vec2 spin; layout(location=6) in vec4 col;
uniform vec3 cam; uniform vec4 look; uniform vec2 lens;
out vec3 vn; out vec3 vp; out vec2 vuv; out vec4 vc; out float vz;
vec3 turn(vec3 a) {
  float ct = cos(spin.y), st = sin(spin.y), cy = cos(spin.x), sy = sin(spin.x);
  a = vec3(a.x, a.y * ct - a.z * st, a.y * st + a.z * ct);
  return vec3(a.x * cy + a.z * sy, a.y, -a.x * sy + a.z * cy);
}
void main() {
  vec3 w = at + turn(p * size), d = w - cam;
  vn = turn(n / max(size, vec3(1e-6))); vp = w; vuv = uv; vc = col;
  float x = d.x * look.y - d.z * look.x, z = d.x * look.x + d.z * look.y;
  float y = d.y * look.w - z * look.z; z = d.y * look.z + z * look.w;
  vz = z;
  gl_Position = vec4(x * lens.x, y * lens.y, (z * 500.05 - 50.0) / 499.95, z);
}`));
  gl.attachShader(prog, part(gl.FRAGMENT_SHADER, `#version 300 es
precision highp float;
in vec3 vn; in vec3 vp; in vec2 vuv; in vec4 vc; in float vz;
uniform vec4 light; uniform vec2 fog; uniform vec3 cam;
out vec4 o;
void main() {
  vec3 n = normalize(vn), l = light.w > 0.5 ? normalize(light.xyz - vp) : normalize(vec3(0.5, 0.8, -0.35));
  vec3 c = vc.rgb;
  if (vc.a > 0.5) { // a cube
    float s = abs(n.y) > 0.5 ? (n.y > 0.0 ? 1.0 : 0.5) : abs(n.x) > 0.5 ? 0.8 : 0.64;
    float e = min(min(vuv.x, 1.0 - vuv.x), min(vuv.y, 1.0 - vuv.y));
    c *= s * (e < 0.04 ? 0.72 : 1.0);
  } else {
    vec3 h = normalize(l + normalize(cam - vp));
    c = c * (0.35 + 0.65 * max(dot(n, l), 0.0)) + 0.25 * pow(max(dot(n, h), 0.0), 40.0);
  }
  float f = clamp((vz - fog.x) / (fog.y - fog.x), 0.0, 1.0);
  o = vec4(mix(c, vec3(120.0, 190.0, 250.0) / 255.0, f), 1.0);
}`));
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(prog));
  const u = {}; for (const n of ["cam", "look", "lens", "light", "fog"]) u[n] = gl.getUniformLocation(prog, n);
  const kinds = {};
  for (const k of ["cube", "block", "ball", "cone", "tube"]) {
    const vao = gl.createVertexArray(), m = mesh(k), inst = gl.createBuffer();
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ARRAY_BUFFER, m, gl.STATIC_DRAW);
    [[0, 3, 0], [1, 3, 12], [2, 2, 24]].forEach(([i, n, off]) => { gl.enableVertexAttribArray(i); gl.vertexAttribPointer(i, n, gl.FLOAT, false, 32, off); });
    gl.bindBuffer(gl.ARRAY_BUFFER, inst);
    [[3, 3, 0], [4, 3, 12], [5, 2, 24], [6, 4, 32]].forEach(([i, n, off]) => { gl.enableVertexAttribArray(i); gl.vertexAttribPointer(i, n, gl.FLOAT, false, 48, off); gl.vertexAttribDivisor(i, 1); });
    kinds[k] = { vao, inst, count: m.length / 8 };
  }
  cv.addEventListener("webglcontextlost", e => { e.preventDefault(); $gl = null; });
  return $gl = { ok: true, gl, cv, prog, u, kinds };
}
function drawGl() {
  const G = gl3d();
  if (!G.ok) return false;
  const { gl, cv, prog, u, kinds } = G;
  if (cv.width !== $W || cv.height !== $H) { cv.width = $W; cv.height = $H; }
  gl.viewport(0, 0, $W, $H); gl.enable(gl.DEPTH_TEST);
  gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
  gl.useProgram(prog);
  const [x, y, z, turn, look] = CAM, r = Math.PI / 180, f = 1 / Math.tan(35 * r), fog = fogNow();
  gl.uniform3f(u.cam, x, y, z);
  gl.uniform4f(u.look, Math.sin(turn * r), Math.cos(turn * r), Math.sin(look * r), Math.cos(look * r));
  gl.uniform2f(u.lens, f * $H / $W, f);
  gl.uniform4f(u.light, ...($light || [0, 0, 0]), $light ? 1 : 0);
  gl.uniform2f(u.fog, fog[0], fog[1]);
  const by = { cube: [], block: [], ball: [], cone: [], tube: [] };
  for (const c of CUBES) by.cube.push(c[0] + 0.5, c[1] + 0.5, c[2] + 0.5, 1, 1, 1, 0, 0, c[3] / 255, c[4] / 255, c[5] / 255, 1);
  for (const s of SHAPES) by[s.kind].push(...s.at, ...s.size, s.spin[0] * r, s.spin[1] * r, s.pen[0] / 255, s.pen[1] / 255, s.pen[2] / 255, 0);
  for (const k in by) {
    if (!by[k].length) continue;
    gl.bindVertexArray(kinds[k].vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, kinds[k].inst);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(by[k]), gl.DYNAMIC_DRAW);
    gl.drawArraysInstanced(gl.TRIANGLES, 0, kinds[k].count, by[k].length / 12);
  }
  $ctx.drawImage(cv, 0, 0);
  return true;
}
function fogNow() { return $fog || (SHAPES.length ? [40, 120] : [8, 16]); }
function shape(kind, at, size, line) {
  needWin(line);
  if ([...at, ...size].every(Number.isFinite)) SHAPES.push({ kind, at, size: size.map(Math.abs), spin: $spin, pen: $pen });
}
function w_ball(x, y, z, s, line) { shape("ball", [x, y, z], [s, s, s], line); }
function w_block(x, y, z, w, h, d, line) { shape("block", [x, y, z], [w, h, d], line); }
function w_cone(x, y, z, s, h, line) { shape("cone", [x, y, z], [s, h, s], line); }
function w_tube(x, y, z, s, h, line) { shape("tube", [x, y, z], [s, h, s], line); }
function w_spin(turn, tilt, line) { needWin(line); $spin = [turn, tilt]; }
function w_light(x, y, z, line) { needWin(line); $light = [x, y, z]; }
function w_fog(a, b, line) {
  needWin(line);
  if (!(a >= 0 && b > a)) die(line, "`fog` needs where it starts, then where it hides everything.", "the second number must be bigger, like: fog 20 80");
  $fog = [a, b];
}
// no graphics card: the same shapes, drawn by hand
const $mesh = {};
function shapesByHand(sw, sh, tr, f) {
  const [cx, cy, cz] = CAM, r = Math.PI / 180;
  for (const s of SHAPES) {
    const m = $mesh[s.kind] || ($mesh[s.kind] = mesh(s.kind)), [a, b] = s.spin;
    const ct = Math.cos(b * r), st = Math.sin(b * r), cw = Math.cos(a * r), sw2 = Math.sin(a * r);
    const spin = (x, y, z) => { const y2 = y * ct - z * st, z2 = y * st + z * ct; return [x * cw + z2 * sw2, y2, -x * sw2 + z2 * cw]; };
    for (let i = 0; i < m.length; i += 24) {
      const p = [0, 8, 16].map(k => { const q = spin(m[i + k] * s.size[0], m[i + k + 1] * s.size[1], m[i + k + 2] * s.size[2]); return [q[0] + s.at[0], q[1] + s.at[1], q[2] + s.at[2]]; });
      let n = [0, 1, 2].map(k => (m[i + 3 + k] + m[i + 11 + k] + m[i + 19 + k]) / Math.max(1e-6, s.size[k])); n = spin(...n);
      const l = Math.hypot(...n) || 1; n = n.map(x => x / l);
      const c = [0, 1, 2].map(k => (p[0][k] + p[1][k] + p[2][k]) / 3);
      if (n[0] * (cx - c[0]) + n[1] * (cy - c[1]) + n[2] * (cz - c[2]) <= 0) continue;
      let L = $light ? $light.map((x, k) => x - c[k]) : [0.5, 0.8, -0.35]; const q = Math.hypot(...L) || 1;
      const k = 0.35 + 0.65 * Math.max(0, (n[0] * L[0] + n[1] * L[1] + n[2] * L[2]) / q);
      const pts = p.map(v => { const o = [0, 0, 0]; tr(v[0], v[1], v[2], o); return [o[0], o[1], o[2], 0.5, 0.5]; });
      polyByHand(pts, s.pen.map(x => x * k), sw, sh, f);
    }
  }
}
function polyByHand(poly, base, sw, sh, f) {
  const NEAR = 0.05, out = [];
  for (let i = 0; i < poly.length; i++) {
    const a = poly[i], b = poly[(i + 1) % poly.length];
    if (a[2] >= NEAR) out.push(a);
    if ((a[2] >= NEAR) !== (b[2] >= NEAR)) { const s = (NEAR - a[2]) / (b[2] - a[2]); out.push(a.map((x, k) => k === 2 ? NEAR : x + (b[k] - x) * s)); }
  }
  if (out.length < 3) return;
  const pts = out.map(p => { const iz = 1 / p[2]; return [sw / 2 + p[0] * iz * f, sh / 2 - p[1] * iz * f, iz, p[3] * iz, p[4] * iz]; });
  for (let i = 1; i < pts.length - 1; i++) raster(sw, sh, pts[0], pts[i], pts[i + 1], base);
}
