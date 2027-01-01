// ---- big games: a full-page window, mouse grab, sounds you make, and the graphics card itself ----
const clamp3 = (x, a, b) => x < a ? a : x > b ? b : x, mix3 = (a, b, t) => a + (b - a) * t;
const angle = (x, y) => Math.atan2(y, x) * 180 / Math.PI;
const clock = () => performance.now();
function lfill(n, v, line) {
  if (!(n >= 0 && n <= 1e8)) die(line, "`fill` needs how many things to make, from 0 to 100 million.", "like: fill(100, 0)");
  return new Array(Math.trunc(n)).fill(v);
}
function $stuck() {
  $n = 0;
  throw new LakErr(0, "A loop has gone round a billion times without stopping.", "check its `loopend if` line can really happen.");
}

let $big = null, $sharp = 1, $size = 22, $from = "left", $solid = 1;
const $taps = new Set();
let $whl = 0, $dx = 0, $dy = 0, $typing = "";
const $clicks = ["click", "middleclick", "rightclick"];
function x_bigscreen(line, title) {
  if ($ctx) die(line, "A window is already open.", "only use bigscreen or window once, before your loop.");
  document.title = title;
  document.body.classList.add("lak-big");
  const cv = document.createElement("canvas");
  cv.id = "lak-gl";
  $canvas.before(cv);
  const gl = cv.getContext("webgl2", { alpha: false, antialias: true, powerPreference: "high-performance" });
  if (!gl) die(line, "This browser can't use the graphics card (WebGL 2).", "try Chrome, Edge or Firefox, with hardware acceleration switched on.");
  $canvas.hidden = false;
  $ctx = $canvas.getContext("2d");
  $big = { gl, cv, kept: [null], shader: null, quads: null, quadMax: 0 };
  $inputs();
  const fit = () => {
    const dpr = Math.min(2, window.devicePixelRatio || 1);
    $W = Math.max(50, window.innerWidth); $H = Math.max(50, window.innerHeight);
    $canvas.width = Math.round($W * dpr); $canvas.height = Math.round($H * dpr);
    $ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    $ctx.textBaseline = "top"; $ctx.lineCap = "round"; $ctx.imageSmoothingEnabled = false;
    $pens();
    cv.width = Math.max(1, Math.round($W * dpr * $sharp)); cv.height = Math.max(1, Math.round($H * dpr * $sharp));
    for (const t of $big.kept) if (t && t.fit) $makeTarget(t);
  };
  $big.fit = fit;
  fit();
  window.addEventListener("resize", fit);
  window.addEventListener("wheel", e => { $whl += Math.sign(e.deltaY); e.preventDefault(); }, { passive: false });
  document.addEventListener("mousemove", e => {
    if (document.pointerLockElement === $canvas && Math.abs(e.movementX) < 400 && Math.abs(e.movementY) < 400) { $dx += e.movementX; $dy += e.movementY; }
  });
  cv.addEventListener("webglcontextlost", () => showProblem(new LakErr(line, "The graphics card stopped answering.", "reload the page.")));
}
function $pens() {
  $ctx.font = ($size > 30 ? "800 " : "600 ") + $size + "px ui-rounded, 'Segoe UI Variable Display', 'Segoe UI', system-ui, sans-serif";
  $ctx.textAlign = $from; $ctx.globalAlpha = $solid;
}
function needBig(line) { if (!$big) die(line, "This needs a big screen first.", "put this near the top of your program:  bigscreen \"My game\""); return $big; }
function x_screenwide(line) { needWin(line); return $W; }
// seconds between the last two pictures, by the screen's own clock (steadier than clock())
function x_frametime(line) { needBig(line); return $picGap; }
function x_screentall(line) { needWin(line); return $H; }
function x_sharpness(line, n) { needBig(line); n = clamp3(n, 0.25, 1); if (n !== $sharp) { $sharp = n; $big.fit(); } }
function x_wipe(line) {
  needWin(line);
  if (!$big) return w_clear();
  $ctx.clearRect(0, 0, $W, $H);
  if ($solid !== 1) { $solid = 1; $pens(); }
}
function x_see_through(line, n) { needWin(line); $solid = clamp3(n, 0, 1); $ctx.globalAlpha = $solid; }
function x_letter_size(line, n) { needWin(line); n = clamp3(n, 4, 400); if (n !== $size) { $size = n; $pens(); } }
function x_letters_from(line, s) {
  needWin(line);
  const w = { left: "left", middle: "center", center: "center", right: "right" }[s.trim().toLowerCase()];
  if (!w) die(line, "`letters_from` needs left, middle or right.", "like: letters_from \"middle\"");
  $from = w; $ctx.textAlign = w;
}
function x_textwide(line, s) { needWin(line); return $ctx.measureText(s).width; }
function w_roundbox(x, y, w, h, r, line) {
  needWin(line); flush3d();
  $ctx.fillStyle = css();
  $ctx.beginPath(); $ctx.roundRect(x, y, Math.max(0, w), Math.max(0, h), Math.max(0, Math.min(r, w / 2, h / 2))); $ctx.fill();
}
// image "ship.png" x y 64 64: a picture from a file. It comes in the moment it's there
const $pics = new Map();
function $pic(line, name) {
  let p = $pics.get(name);
  if (!p) {
    p = new Image(); p.$bad = false;
    p.onerror = () => { p.$bad = true; };
    p.src = (globalThis.$PICS || {})[name] || name;
    $pics.set(name, p);
  }
  if (p.$bad) die(line, "I can't open the picture \"" + name + "\".", "check the name, and that the file is in the same folder as the page.");
  return p.complete && p.naturalWidth ? p : null;
}
function x_image(line, name, x, y, w, h) {
  needWin(line); flush3d();
  const p = $pic(line, name);
  if (p) $ctx.drawImage(p, x, y, w, h);
}
function x_image_turned(line, name, x, y, w, h, turn) {
  needWin(line); flush3d();
  const p = $pic(line, name);
  if (!p) return;
  $ctx.save(); $ctx.translate(x + w / 2, y + h / 2); $ctx.rotate(turn * Math.PI / 180); $ctx.drawImage(p, -w / 2, -h / 2, w, h); $ctx.restore();
}
// image_frame "walk.png" 3 8 x y 64 64: picture 3 of 8 (the first is 0) that stand side by side in one file
function x_image_frame(line, name, which, many, x, y, w, h) {
  needWin(line); flush3d();
  many = Math.round(many);
  if (!(many >= 1)) die(line, "A picture can't have " + numtxt(many) + " parts.", "say how many small pictures stand side by side in the file, like 8.");
  const p = $pic(line, name), wide = p ? p.naturalWidth / many : 0, k = (Math.floor(which) % many + many) % many;
  if (p) $ctx.drawImage(p, k * wide, 0, wide, p.naturalHeight, x, y, w, h);
}
// game_button(220, 200, 200, 50, "Play"): draws a button, and says yes the moment it's clicked
function x_game_button(line, x, y, w, h, words, col = "blue") {
  needWin(line); flush3d();
  const c = $anyCol(line, col), mx = w_mousex(line) - $vx, my = w_mousey(line) - $vy, on = mx >= x && mx < x + w && my >= y && my < y + h;
  const bright = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11, to = on ? 1.18 : 1;
  $ctx.save();
  $ctx.fillStyle = "rgb(" + c.map(v => Math.min(255, v * to + (on ? 14 : 0)) | 0).join(",") + ")";
  $ctx.beginPath(); $ctx.roundRect(x, y, Math.max(0, w), Math.max(0, h), Math.max(0, Math.min(12, w / 2, h / 2))); $ctx.fill();
  $ctx.fillStyle = bright > 150 ? "#111" : "#fff";
  $ctx.font = "bold " + clamp3(Math.round(h * 0.42), 10, 60) + "px system-ui, sans-serif"; $ctx.textAlign = "center"; $ctx.textBaseline = "middle";
  $ctx.fillText(words, x + w / 2, y + h / 2, Math.max(1, w - 12));
  $ctx.restore();
  return x_tapped(line, "click") && on;
}
function $anyCol(line, col) {
  const s = col.trim().toLowerCase(), m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/.exec(s), c = m ? m.slice(1).map(v => parseInt(v, 16)) : COLS[s];
  if (!c) die(line, "I don't know the colour \"" + col + "\".", "try a name like red or sky, or a colour code like \"#8d5a34\".");
  return c;
}
// every_seconds(2): yes once every 2 seconds. Each place in the program that asks has its own count
const $everys = new Map();
function x_every_seconds(line, n) {
  if (!(n > 0)) die(line, "`every_seconds` needs a number bigger than 0.", "like: if every_seconds(2), add_bat()");
  const now = performance.now() / 1000, at = $everys.get(line + "|" + n);
  if (at === undefined) { $everys.set(line + "|" + n, now); return false; }
  if (now - at < n) return false;
  $everys.set(line + "|" + n, now - at < n * 2 ? at + n : now); // after a pause it doesn't catch up
  return true;
}
// shake 8: the picture shakes for a moment, and so does a controller or a phone that can
let $shakes = 0, $shakeTo = 0;
function x_shake(line, n) {
  needWin(line);
  n = clamp3(n, 0, 60);
  try { if (navigator.vibrate && navigator.userActivation && navigator.userActivation.hasBeenActive) navigator.vibrate(Math.round(n * 8)); } catch (e) { }
  for (const p of navigator.getGamepads ? navigator.getGamepads() : []) if (p && p.vibrationActuator) p.vibrationActuator.playEffect("dual-rumble", { duration: 200, strongMagnitude: Math.min(1, n / 20), weakMagnitude: Math.min(1, n / 10) }).catch(() => { });
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const run = $shakeTo > performance.now();
  $shakes = Math.max(run ? $shakes : 0, n); $shakeTo = performance.now() + 300;
  if (run) return;
  const c = $ctx.canvas, go = () => {
    const left = ($shakeTo - performance.now()) / 300;
    if (left <= 0) { c.style.translate = ""; return; }
    const r = () => ((Math.random() * 2 - 1) * $shakes * left).toFixed(1) + "px";
    c.style.translate = r() + " " + r();
    requestAnimationFrame(go);
  };
  go();
}
// float_text x y "+10" "yellow": words that rise and fade by themselves
function x_float_text(line, x, y, words, col = "white") {
  needWin(line);
  $sparks.push([x + $vx, y + $vy, 0, 0, 1, "rgb(" + $anyCol(line, col).join(",") + ")", words]);
}
// play_file "boom.mp3" 0.5: a sound from a file, while the game goes on
const $noises = new Map();
function $soundFile(line, name) {
  let a = $noises.get(name);
  if (!a) {
    a = new Audio(); a.preload = "auto";
    a.onerror = () => { a.$bad = true; };
    a.src = (globalThis.$PICS || {})[name] || name;
    $noises.set(name, a);
  }
  if (a.$bad) die(line, "I can't play the sound \"" + name + "\".", "check the name, and that it's an mp3, wav, ogg or m4a file in the same folder as the page.");
  return a;
}
function x_play_file(line, name, loud = 1) {
  const a = $soundFile(line, name), one = a.paused || a.ended ? a : a.cloneNode();
  one.volume = clamp3(loud, 0, 1);
  if (one === a && a.currentTime) a.currentTime = 0;
  one.play().catch(() => { }); // browsers stay quiet until the first click or key
}
// music "C4 E4 G4 -": plays the notes again and again, softly, while the game goes on. "" stops it
const $songs = {
  happy: ["C4 E4 G4 E4 A4 G4 E4 - F4 A4 C5 A4 G4 E4 D4 -", 0.2], calm: ["C4 - G4 - E4 - G4 - A3 - E4 - C4 - E4 -", 0.32],
  danger: ["A3 A3 C4 A3 D4 A3 C4 B3 A3 A3 C4 A3 E4 D4 C4 B3", 0.15], night: ["A3 - E4 - D4 C4 - B3 - E4 - G3 -", 0.36], race: ["E4 E4 G4 A4 E4 E4 B4 A4 E4 E4 G4 A4 D4 D4 B3 D4", 0.14],
};
let $song = null;
function x_music(line, what, beat = 0) {
  const w = what.trim(), ready = Object.hasOwn($songs, w.toLowerCase()) ? $songs[w.toLowerCase()] : null, text = ready ? ready[0] : w;
  const loud = clamp3(beat || 0.5, 0, 1);
  beat = clamp3(beat || (ready ? ready[1] : 0.25), 0.05, 4);
  const id = text + "|" + beat;
  if ($song && $song.id === id) return;
  if ($song) { clearInterval($song.go); if ($song.a) $song.a.pause(); $song = null; }
  if (!text) return;
  if (/\.(mp3|wav|ogg|m4a)$/i.test(text)) { // a song from a file. The second number is how loud
    const a = $soundFile(line, text).cloneNode(), go = () => { if (document.hidden) a.pause(); else if (a.paused) a.play().catch(() => { }); };
    a.loop = true; a.volume = loud;
    $song = { id, a, go: setInterval(go, 400) };
    return go();
  }
  const notes = text.split(/\s+/).map(n => {
    if (n === "-") return 0;
    const m = /^([A-Ga-g])([#b]?)([0-8])?$/.exec(n);
    if (!m) die(line, "`" + n + "` isn't a note I know.", "write notes like C4, F#4 or Bb3 with spaces between them, - for a rest, or one of: " + Object.keys($songs).join(", "));
    return 440 * 2 ** (({ c: -9, d: -7, e: -5, f: -4, g: -2, a: 0, b: 2 })[m[1].toLowerCase()] / 12 + (m[2] === "#" ? 1 : m[2] === "b" ? -1 : 0) / 12 + ((m[3] === undefined ? 4 : +m[3]) - 4));
  });
  const s = $song = { id, k: 0, at: 0 };
  s.go = setInterval(() => {
    const ac = $ac;
    if (!ac || ac.state !== "running" || document.hidden) { s.at = 0; return; }
    if (!s.at || s.at < ac.currentTime) s.at = ac.currentTime + 0.05;
    while (s.at < ac.currentTime + 0.3) {
      const f = notes[s.k++ % notes.length];
      if (f) {
        const o = ac.createOscillator(), gn = ac.createGain();
        o.type = "triangle"; o.frequency.value = f;
        gn.gain.setValueAtTime(0.05, s.at); gn.gain.exponentialRampToValueAtTime(0.001, s.at + beat * 1.6);
        o.connect(gn).connect(ac.destination); o.start(s.at); o.stop(s.at + beat * 1.7);
      }
      s.at += beat;
    }
  }, 100);
}
const $sprites = [null];
function $pixels(l, w, h, line, deep = 1) {
  const n = w * h * deep * 4;
  if (l.length < n) die(line, "This picture needs " + n + " numbers (red, green, blue, solid for each dot), but the list has " + l.length + ".", "check the width and height.");
  const p = new Uint8ClampedArray(n);
  for (let i = 0; i < n; i++) p[i] = l[i];
  return p;
}
function x_sprite(line, l, w, h) {
  const c = document.createElement("canvas");
  c.width = w; c.height = h;
  c.getContext("2d").putImageData(new ImageData($pixels(l, w, h, line), w, h), 0, 0);
  return $sprites.push(c) - 1;
}
function x_stamp(line, s, x, y, w, h) {
  needWin(line);
  if (!$sprites[s]) die(line, "There's no picture number " + numtxt(s) + ".", "make one first with sprite(...).");
  $ctx.drawImage($sprites[s], x, y, w, h);
}

// ---- keys and mouse ----
function x_tapped(line, k) {
  k = k.trim().toLowerCase();
  if (!$clicks.includes(k)) w_key(k, line); else if (k === "rightclick") $padSee(k, line);
  return $taps.has(k === "esc" ? "escape" : k);
}
function x_typed(line) { $padSee("letters", line); return $typing; }
// the phone's own keyboard, for a game that asks what was typed
let $typeBox = null;
function $typeOn() {
  if (!$typeBox) {
    $typeBox = document.createElement("input");
    $typeBox.setAttribute("aria-label", "Type here"); $typeBox.autocapitalize = "off"; $typeBox.autocomplete = "off";
    $typeBox.style.cssText = "position:fixed;left:0;bottom:0;width:1px;height:1px;opacity:0;border:0;padding:0;font-size:16px";
    document.body.append($typeBox);
    // one letter always waits in the box, so there's something for backspace to take away
    $typeBox.addEventListener("input", () => {
      const v = $typeBox.value;
      if (v === "") $taps.add("backspace"); else $typing += v.replace("\u200b", "");
      $typeBox.value = "\u200b";
    });
    $typeBox.addEventListener("keydown", e => { if (e.key === "Enter") { $taps.add("enter"); $typeBox.blur(); } });
  }
  $typeBox.value = "\u200b";
  $typeBox.focus();
}
function x_wheel(line) { $padSee("wheel", line); return $whl; }
function x_grab_mouse(line) {
  needWin(line);
  $grabs = true;
  if ($padOn) { if (!$grabTouch) { $grabTouch = $padNew = true; $padKeys.clear(); } return; } // the menus' keys make room for the game's own
  if (document.pointerLockElement === $canvas) return;
  // the mouse's own movement first: Windows' speeding-up makes turning jumpy. Older browsers get the plain kind.
  const plain = () => { try { const p = $canvas.requestPointerLock(); if (p && p.catch) p.catch(() => { }); } catch (e) { } };
  try { const p = $canvas.requestPointerLock({ unadjustedMovement: true }); if (p && p.catch) p.catch(e => { if (e && e.name === "NotSupportedError") plain(); }); } catch (e) { plain(); }
}
function x_free_mouse() { if ($grabTouch) { $grabTouch = $lb = false; $padNew = true; } if (document.pointerLockElement) document.exitPointerLock(); }
function x_grabbed() { return $grabTouch || document.pointerLockElement === $canvas; }
function x_movedx() { return $dx; }
function x_movedy() { return $dy; }
function $newTurn() { $taps.clear(); $whl = $dx = $dy = 0; $typing = ""; for (const k of $stickTaps.splice(0)) $taps.add(k); if ($stickNext) { $whl = 1; $stickNext = false; } }

// ---- sounds made from a list of numbers from -1 to 1, 22050 every second ----
const $sounds = [null];
function x_make_sound(line, l) {
  if (!l.length) die(line, "This sound has no numbers in it.", "add numbers from -1 to 1, 22050 for every second.");
  const b = new AudioBuffer({ length: l.length, sampleRate: 22050, numberOfChannels: 1 }), d = b.getChannelData(0);
  for (let i = 0; i < l.length; i++) d[i] = l[i];
  return $sounds.push(b) - 1;
}
let $mix = null;
function x_play(line, s, loud = 1, speed = 1, side = 0) {
  const b = $sounds[s];
  if (!b) die(line, "There's no sound number " + numtxt(s) + ".", "make one first with make_sound(...).");
  if (!$ac || $ac.state !== "running" || !(loud > 0.002)) return; // browsers stay quiet until the first click or key
  if (!$mix) { $mix = $ac.createDynamicsCompressor(); $mix.connect($ac.destination); }
  const src = $ac.createBufferSource(), vol = $ac.createGain(), pan = $ac.createStereoPanner();
  src.buffer = b; src.playbackRate.value = clamp3(speed, 0.05, 8);
  vol.gain.value = Math.min(loud, 4); pan.pan.value = clamp3(side, -1, 1);
  src.connect(vol).connect(pan).connect($mix);
  src.start();
}

// ---- the graphics card ----
function $kept(id, kind, line, what) {
  const t = $big && $big.kept[id];
  if (!t || t.kind !== kind) die(line, "There's no " + what + " number " + numtxt(id) + ".", "make it first and keep the number you get back.");
  return t;
}
function x_gpu_shader(line, corners, colours) {
  const { gl, kept } = needBig(line);
  const top = "#version 300 es\nprecision highp float;\nprecision highp int;\nprecision highp sampler2DArray;\nprecision highp sampler2DShadow;\n";
  const prog = gl.createProgram();
  for (const [type, src, name] of [[gl.VERTEX_SHADER, corners, "first"], [gl.FRAGMENT_SHADER, colours, "second"]]) {
    const s = gl.createShader(type);
    gl.shaderSource(s, top + src); gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) die(line, "The graphics card can't read the " + name + " part of this shader:\n  " + gl.getShaderInfoLog(s).replace(/0:(\d+)/g, (_, n) => "line " + (n - 5)).trim(), "fix that line of the shader.");
    gl.attachShader(prog, s);
  }
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) die(line, "The two parts of this shader don't fit together:\n  " + gl.getProgramInfoLog(prog).trim(), "what goes `out` of the first part must come `in` to the second.");
  return kept.push({ kind: "shader", prog, at: new Map() }) - 1;
}
function x_gpu_use(line, id) { const s = $kept(id, "shader", line, "shader"); $big.shader = s; $big.gl.useProgram(s.prog); }
function $spot(name, line) {
  const s = needBig(line).shader;
  if (!s) die(line, "No shader is being used yet.", "write  gpu_use my_shader  before this line.");
  let p = s.at.get(name);
  if (p === undefined) s.at.set(name, p = $big.gl.getUniformLocation(s.prog, name));
  return p; // null when the shader doesn't use that name, which the card ignores
}
function x_gpu_give(line, name, a, b, c, d) {
  const p = $spot(name, line), gl = $big.gl;
  if (d !== undefined) gl.uniform4f(p, a, b, c, d);
  else if (c !== undefined) gl.uniform3f(p, a, b, c);
  else if (b !== undefined) gl.uniform2f(p, a, b);
  else gl.uniform1f(p, a);
}
function x_gpu_matrix(line, name, l) {
  if (l.length !== 16) die(line, "A matrix has 16 numbers, but this list has " + l.length + ".", "");
  $big.gl.uniformMatrix4fv($spot(name, line), false, l);
}
let $scratch = new Float32Array(1 << 16);
function $load(m, l, n) {
  const gl = $big.gl;
  if ($scratch.length < n) $scratch = new Float32Array(Math.ceil(n * 1.5));
  for (let i = 0; i < n; i++) $scratch[i] = l[i];
  gl.bindBuffer(gl.ARRAY_BUFFER, m.buf);
  gl.bufferData(gl.ARRAY_BUFFER, $scratch.subarray(0, n), m.moves ? gl.STREAM_DRAW : gl.STATIC_DRAW);
  m.points = Math.floor(n / m.each);
  if (m.quads) $quadOrder(m.points / 4);
}
function $quadOrder(n) {
  const G = $big, gl = G.gl;
  if (n <= G.quadMax) return;
  G.quadMax = Math.max(16384, Math.ceil(n * 1.5));
  const o = new Uint32Array(G.quadMax * 6);
  for (let i = 0, k = 0; i < G.quadMax; i++) { const a = i * 4; o[k++] = a; o[k++] = a + 1; o[k++] = a + 2; o[k++] = a; o[k++] = a + 2; o[k++] = a + 3; }
  gl.bindVertexArray(null);
  if (!G.quads) G.quads = gl.createBuffer();
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, G.quads);
  gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, o, gl.STATIC_DRAW);
}
function $mesh2(line, l, layout, quads) {
  const { gl, kept } = needBig(line);
  const sizes = layout.trim().split(/\s+/).map(Number);
  if (!sizes.length || sizes.some(s => !(s >= 1 && s <= 4 && Number.isInteger(s)))) die(line, "The layout says how many numbers each part of a point has, from 1 to 4.", "like: \"3 3 2\" for a place, a direction and a picture spot.");
  const m = { kind: "mesh", quads, each: sizes.reduce((a, b) => a + b, 0), vao: gl.createVertexArray(), buf: gl.createBuffer(), points: 0, moves: false };
  if (quads) $quadOrder(1);
  $load(m, l, l.length);
  gl.bindVertexArray(m.vao);
  gl.bindBuffer(gl.ARRAY_BUFFER, m.buf);
  let off = 0;
  sizes.forEach((s, i) => { gl.enableVertexAttribArray(i); gl.vertexAttribPointer(i, s, gl.FLOAT, false, m.each * 4, off); off += s * 4; });
  if (quads) gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, $big.quads);
  gl.bindVertexArray(null);
  const free = $big.free || ($big.free = []);
  if (free.length) { const id = free.pop(); kept[id] = m; return id; }
  return kept.push(m) - 1;
}

function x_gpu_mesh(line, l, layout) { return $mesh2(line, l, layout, false); }
function x_gpu_quads(line, l, layout) { return $mesh2(line, l, layout, true); }
function x_gpu_remesh(line, id, l, n) { const m = $kept(id, "mesh", line, "mesh"); m.moves = true; $load(m, l, n === undefined ? l.length : Math.min(n, l.length)); }
function x_gpu_draw(line, id) {
  const m = $kept(id, "mesh", line, "mesh"), gl = $big.gl;
  if (!m.points) return;
  gl.bindVertexArray(m.vao);
  if (m.quads) gl.drawElements(gl.TRIANGLES, m.points / 4 * 6, gl.UNSIGNED_INT, 0); else gl.drawArrays(gl.TRIANGLES, 0, m.points);
}
function x_gpu_drop(line, id) {
  const m = $kept(id, "mesh", line, "mesh"), gl = $big.gl;
  gl.deleteVertexArray(m.vao); gl.deleteBuffer(m.buf);
  $big.kept[id] = null; $big.free.push(id);
}
function x_gpu_layers(line, l, size, layers) {
  const { gl, kept } = needBig(line), tex = gl.createTexture(), T = gl.TEXTURE_2D_ARRAY;
  gl.activeTexture(gl.TEXTURE0); gl.bindTexture(T, tex);
  gl.texImage3D(T, 0, gl.RGBA8, size, size, layers, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array($pixels(l, size, size, line, layers).buffer));
  gl.generateMipmap(T);
  gl.texParameteri(T, gl.TEXTURE_MAG_FILTER, gl.NEAREST); gl.texParameteri(T, gl.TEXTURE_MIN_FILTER, gl.NEAREST_MIPMAP_LINEAR);
  gl.texParameteri(T, gl.TEXTURE_MAX_LEVEL, 4);
  const ext = gl.getExtension("EXT_texture_filter_anisotropic");
  if (ext) gl.texParameterf(T, ext.TEXTURE_MAX_ANISOTROPY_EXT, 4);
  return kept.push({ kind: "picture", tex, T }) - 1;
}
function x_gpu_picture(line, l, w, h) {
  const { gl, kept } = needBig(line), tex = gl.createTexture(), T = gl.TEXTURE_2D;
  gl.activeTexture(gl.TEXTURE0); gl.bindTexture(T, tex);
  gl.texImage2D(T, 0, gl.RGBA8, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array($pixels(l, w, h, line).buffer));
  gl.texParameteri(T, gl.TEXTURE_MAG_FILTER, gl.NEAREST); gl.texParameteri(T, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
  return kept.push({ kind: "picture", tex, T }) - 1;
}
function $makeTarget(t) {
  const { gl, cv } = $big, T = gl.TEXTURE_2D;
  const w = t.w || cv.width, h = t.h || cv.height;
  gl.activeTexture(gl.TEXTURE0);
  if (!t.tex) { t.tex = gl.createTexture(); t.frame = gl.createFramebuffer(); if (!t.deep) t.depth = gl.createRenderbuffer(); }
  gl.bindTexture(T, t.tex); gl.bindFramebuffer(gl.FRAMEBUFFER, t.frame);
  if (t.deep) {
    gl.texImage2D(T, 0, gl.DEPTH_COMPONENT24, w, h, 0, gl.DEPTH_COMPONENT, gl.UNSIGNED_INT, null);
    gl.texParameteri(T, gl.TEXTURE_COMPARE_MODE, gl.COMPARE_REF_TO_TEXTURE); gl.texParameteri(T, gl.TEXTURE_COMPARE_FUNC, gl.LEQUAL);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, T, t.tex, 0);
    gl.drawBuffers([gl.NONE]); gl.readBuffer(gl.NONE);
  } else {
    gl.texImage2D(T, 0, gl.RGBA8, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, T, t.tex, 0);
    gl.bindRenderbuffer(gl.RENDERBUFFER, t.depth);
    gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT24, w, h);
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, t.depth);
  }
  for (const k of [gl.TEXTURE_MAG_FILTER, gl.TEXTURE_MIN_FILTER]) gl.texParameteri(T, k, gl.LINEAR);
  for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(T, k, gl.CLAMP_TO_EDGE);
  gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  t.wide = w; t.tall = h;
}
function x_gpu_target(line, w, h, kind) {
  const { kept } = needBig(line), deep = kind.trim().toLowerCase() === "depth";
  const t = { kind: "picture", T: $big.gl.TEXTURE_2D, w, h, deep, fit: !w || !h };
  $makeTarget(t);
  return kept.push(t) - 1;
}
function x_gpu_draw_to(line, id) {
  const { gl, cv } = needBig(line), t = id ? $kept(id, "picture", line, "target") : null;
  if (t && !t.frame) die(line, "That picture can't be drawn on.", "make a target:  gpu_target(512, 512, \"colour\")");
  gl.bindFramebuffer(gl.FRAMEBUFFER, t ? t.frame : null);
  gl.viewport(0, 0, t ? t.wide : cv.width, t ? t.tall : cv.height);
}
function x_gpu_show(line, name, id, slot) {
  const t = $kept(id, "picture", line, "picture"), gl = $big.gl;
  gl.activeTexture(gl.TEXTURE0 + slot); gl.bindTexture(t.T, t.tex);
  gl.uniform1i($spot(name, line), slot);
}
function x_gpu_mode(line, m) {
  const gl = needBig(line).gl, on = (k, v) => v ? gl.enable(k) : gl.disable(k);
  m = m.trim().toLowerCase();
  if (m === "both sides") return gl.disable(gl.CULL_FACE);
  if (m === "on top") { x_gpu_mode(line, "solid"); return gl.clear(gl.DEPTH_BUFFER_BIT); } // what's drawn next goes in front of everything
  if (m === "one side") return gl.enable(gl.CULL_FACE);
  if (!["solid", "glass", "glow", "flat", "shadow"].includes(m)) die(line, "I don't know the mode \"" + m + "\".", "use: solid, glass, glow, flat, shadow, on top, one side or both sides.");
  on(gl.DEPTH_TEST, m !== "flat"); gl.depthMask(m === "solid" || m === "shadow");
  on(gl.BLEND, m !== "solid" && m !== "shadow");
  if (m === "glow") gl.blendFunc(gl.SRC_ALPHA, gl.ONE); else gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  on(gl.POLYGON_OFFSET_FILL, m === "shadow"); if (m === "shadow") gl.polygonOffset(1.5, 3);
  on(gl.CULL_FACE, m === "solid"); gl.depthFunc(gl.LEQUAL);
}
function x_gpu_wipe(line, r, g, b) { const gl = needBig(line).gl; gl.depthMask(true); gl.clearColor(r, g, b, 1); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT); }
