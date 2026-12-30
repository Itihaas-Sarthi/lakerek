// ---- game window (only added when a program draws) ----
type HW = *mut std::ffi::c_void;

#[repr(C)]
struct WndClassW {
    style: u32,
    proc_: unsafe extern "system" fn(HW, u32, usize, isize) -> isize,
    cls_extra: i32,
    wnd_extra: i32,
    inst: HW,
    icon: HW,
    cursor: HW,
    bg: HW,
    menu: *const u16,
    name: *const u16,
}
#[repr(C)]
struct Pt {
    x: i32,
    y: i32,
}
#[repr(C)]
struct Msg {
    hwnd: HW,
    message: u32,
    w: usize,
    l: isize,
    time: u32,
    pt: Pt,
    private: u32,
}
#[repr(C)]
struct Rect {
    l: i32,
    t: i32,
    r: i32,
    b: i32,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(c: *const WndClassW) -> u16;
    fn CreateWindowExW(ex: u32, cls: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: HW, menu: HW, inst: HW, param: HW) -> HW;
    fn DefWindowProcW(h: HW, m: u32, w: usize, l: isize) -> isize;
    fn PeekMessageW(m: *mut Msg, h: HW, a: u32, b: u32, remove: u32) -> i32;
    fn TranslateMessage(m: *const Msg) -> i32;
    fn DispatchMessageW(m: *const Msg) -> isize;
    fn GetDC(h: HW) -> HW;
    fn AdjustWindowRect(r: *mut Rect, style: u32, menu: i32) -> i32;
    fn GetAsyncKeyState(k: i32) -> i16;
    fn GetCursorPos(p: *mut Pt) -> i32;
    fn ScreenToClient(h: HW, p: *mut Pt) -> i32;
    fn LoadCursorW(i: HW, n: *const u16) -> HW;
    fn GetForegroundWindow() -> HW;
    fn SetProcessDPIAware() -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    fn SetViewportOrgEx(dc: HW, x: i32, y: i32, old: *mut Pt) -> i32;
    fn Polygon(dc: HW, p: *const Pt, n: i32) -> i32;
    fn CreateCompatibleDC(dc: HW) -> HW;
    fn CreateCompatibleBitmap(dc: HW, w: i32, h: i32) -> HW;
    fn SelectObject(dc: HW, o: HW) -> HW;
    fn BitBlt(d: HW, x: i32, y: i32, w: i32, h: i32, s: HW, sx: i32, sy: i32, rop: u32) -> i32;
    fn PatBlt(d: HW, x: i32, y: i32, w: i32, h: i32, rop: u32) -> i32;
    fn CreateSolidBrush(c: u32) -> HW;
    fn CreatePen(style: i32, width: i32, c: u32) -> HW;
    fn DeleteObject(o: HW) -> i32;
    fn Ellipse(dc: HW, l: i32, t: i32, r: i32, b: i32) -> i32;
    fn Rectangle(dc: HW, l: i32, t: i32, r: i32, b: i32) -> i32;
    fn MoveToEx(dc: HW, x: i32, y: i32, old: *mut Pt) -> i32;
    fn LineTo(dc: HW, x: i32, y: i32) -> i32;
    fn SetTextColor(dc: HW, c: u32) -> u32;
    fn SetBkMode(dc: HW, m: i32) -> i32;
    fn TextOutW(dc: HW, x: i32, y: i32, s: *const u16, n: i32) -> i32;
    fn CreateFontW(h: i32, w: i32, esc: i32, ori: i32, weight: i32, i: u32, u: u32, s: u32, cs: u32, op: u32, cp: u32, q: u32, pf: u32, face: *const u16) -> HW;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(n: *const u16) -> HW;
}

struct Win {
    hwnd: HW,
    dc: HW,
    mem: HW,
    w: i32,
    h: i32,
    last: std::time::Instant,
    px: *mut u32,
}
#[repr(C)]
struct BmpInfo {
    size: u32,
    w: i32,
    h: i32,
    planes: u16,
    bits: u16,
    comp: u32,
    img: u32,
    xppm: i32,
    yppm: i32,
    used: u32,
    imp: u32,
    colors: [u32; 3],
}
#[link(name = "gdi32")]
extern "system" {
    fn CreateDIBSection(dc: HW, bi: *const BmpInfo, usage: u32, bits: *mut *mut std::ffi::c_void, sec: HW, off: u32) -> HW;
    fn GdiFlush() -> i32;
}

thread_local! {
    static WIN: RefCell<Option<Win>> = RefCell::new(None);
    static CLOSED: Cell<bool> = Cell::new(false);
    static PEN: Cell<u32> = Cell::new(0xFFFFFF);
}

unsafe extern "system" fn wproc(h: HW, m: u32, w: usize, l: isize) -> isize {
    match m {
        0x0010 => {
            CLOSED.with(|c| c.set(true)); // the X button: the program stops at the next show()
            0
        }
        0x0014 => 1, // don't wipe the background (stops flicker)
        _ => DefWindowProcW(h, m, w, l),
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn pump() {
    unsafe {
        let mut m: Msg = std::mem::zeroed();
        while PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, 1) != 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
    if CLOSED.with(|c| c.get()) {
        flush_out();
        last_words();
        std::process::exit(0);
    }
}

fn w_window(w: f64, h: f64, title: String, line: usize) {
    if WIN.with(|x| x.borrow().is_some()) {
        die(line, "A window is already open.".to_string(), "only use window(...) once, before your loop.");
    }
    let null = std::ptr::null_mut();
    unsafe {
        SetProcessDPIAware();
        let inst = GetModuleHandleW(std::ptr::null());
        let cls = wide("LakerekWindow");
        let wc = WndClassW {
            style: 3,
            proc_: wproc,
            cls_extra: 0,
            wnd_extra: 0,
            inst,
            icon: null,
            cursor: LoadCursorW(null, 32512 as *const u16),
            bg: null,
            menu: std::ptr::null(),
            name: cls.as_ptr(),
        };
        RegisterClassW(&wc);
        let style: u32 = 0x00C00000 | 0x00080000 | 0x00020000 | 0x10000000; // title bar, close, minimise, visible
        let (wi, hi) = (w.max(50.0) as i32, h.max(50.0) as i32);
        let mut r = Rect { l: 0, t: 0, r: wi, b: hi };
        AdjustWindowRect(&mut r, style, 0);
        let t = wide(&title);
        let hwnd = CreateWindowExW(0, cls.as_ptr(), t.as_ptr(), style, 0x80000000u32 as i32, 0x80000000u32 as i32, r.r - r.l, r.b - r.t, null, null, inst, null);
        if hwnd.is_null() {
            die(line, "I couldn't open a window.".to_string(), "");
        }
        let dc = GetDC(hwnd);
        let mem = CreateCompatibleDC(dc);
        let bi = BmpInfo { size: 40, w: wi, h: -hi, planes: 1, bits: 32, comp: 0, img: 0, xppm: 0, yppm: 0, used: 0, imp: 0, colors: [0; 3] };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let dib = CreateDIBSection(dc, &bi, 0, &mut bits, null, 0);
        if dib.is_null() || bits.is_null() {
            SelectObject(mem, CreateCompatibleBitmap(dc, wi, hi));
        } else {
            SelectObject(mem, dib);
        }
        SetBkMode(mem, 1);
        SelectObject(mem, CreateFontW(22, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr()));
        PatBlt(mem, 0, 0, wi, hi, 0x00000042);
        WIN.with(|x| *x.borrow_mut() = Some(Win { hwnd, dc, mem, w: wi, h: hi, last: std::time::Instant::now(), px: bits as *mut u32 }));
    }
    pump();
}

fn with_win<T>(line: usize, f: impl FnOnce(&mut Win) -> T) -> T {
    let r = WIN.with(|x| x.borrow_mut().as_mut().map(f));
    match r {
        Some(v) => v,
        None => die(line, "There's no window yet.".to_string(), "open one first, near the top of your program, like: window(400, 300)"),
    }
}

fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r | (g << 8) | (b << 16)
}

fn w_color(name: String, line: usize) {
    let c = match name.trim().to_lowercase().as_str() {
        "red" => rgb(235, 60, 60),
        "green" => rgb(60, 200, 90),
        "blue" => rgb(60, 120, 240),
        "yellow" => rgb(250, 220, 60),
        "orange" => rgb(250, 150, 40),
        "purple" => rgb(160, 90, 230),
        "pink" => rgb(250, 130, 190),
        "white" => rgb(255, 255, 255),
        "black" => rgb(0, 0, 0),
        "gray" | "grey" => rgb(140, 140, 140),
        "cyan" => rgb(60, 220, 230),
        "brown" => rgb(140, 90, 50),
        "darkgreen" => rgb(30, 120, 50),
        "darkgray" | "darkgrey" => rgb(80, 80, 85),
        "sky" => rgb(120, 190, 250),
        "sand" => rgb(230, 210, 140),
        n if n.len() == 7 && n.starts_with('#') && u32::from_str_radix(&n[1..], 16).is_ok() => {
            let v = u32::from_str_radix(&n[1..], 16).unwrap();
            rgb(v >> 16, v >> 8 & 255, v & 255)
        }
        _ => die(line, format!("I don't know the colour \"{}\".", name), "use one of: red, green, darkgreen, blue, sky, yellow, orange, purple, pink, white, black, gray, darkgray, cyan, brown, sand. Or a colour code like \"#ff8800\"."),
    };
    PEN.with(|p| p.set(c));
}

unsafe fn paint(w: &mut Win, width: i32, f: impl FnOnce(HW)) {
    flush3d(w);
    let c = PEN.with(|p| p.get());
    let b = CreateSolidBrush(c);
    let p = CreatePen(0, width, c);
    let ob = SelectObject(w.mem, b);
    let op = SelectObject(w.mem, p);
    f(w.mem);
    SelectObject(w.mem, ob);
    SelectObject(w.mem, op);
    DeleteObject(b);
    DeleteObject(p);
}

fn w_circle(x: f64, y: f64, r: f64, line: usize) {
    with_win(line, |w| unsafe {
        paint(w, 1, |dc| {
            Ellipse(dc, (x - r) as i32, (y - r) as i32, (x + r) as i32, (y + r) as i32);
        })
    })
}
fn w_triangle(a: f64, b: f64, c: f64, d: f64, e: f64, f: f64, line: usize) {
    let p = [Pt { x: a as i32, y: b as i32 }, Pt { x: c as i32, y: d as i32 }, Pt { x: e as i32, y: f as i32 }];
    with_win(line, |w| unsafe { paint(w, 1, |dc| { Polygon(dc, p.as_ptr(), 3); }) })
}
// camera_follow hero.x hero.y: that spot is in the middle of the window, until the picture is shown or  camera_off
thread_local! { static VIEW: Cell<(i32, i32)> = Cell::new((0, 0)); }
fn w_follow(x: f64, y: f64, line: usize) {
    with_win(line, |w| {
        let v = ((w.w as f64 / 2.0 - x).round() as i32, (w.h as f64 / 2.0 - y).round() as i32);
        VIEW.with(|o| o.set(v));
        unsafe { SetViewportOrgEx(w.mem, v.0, v.1, std::ptr::null_mut()) };
    })
}
fn w_follow_off() {
    if VIEW.with(|v| v.replace((0, 0))) != (0, 0) {
        WIN.with(|x| if let Some(w) = x.borrow().as_ref() { unsafe { SetViewportOrgEx(w.mem, 0, 0, std::ptr::null_mut()) }; });
    }
}
// sparks x y orange: a burst of little dots that fly apart and go out by themselves, a bit more every picture
thread_local! {
    static SPARKS: RefCell<Vec<([f64; 5], u32)>> = RefCell::new(Vec::new()); // across, down, their speeds, how much is left
    static SPARK_DICE: Cell<u32> = Cell::new(12345); // its own dice, so  seed  gives the same game as before
}
fn w_sparks(x: f64, y: f64, line: usize) {
    let c = with_win(line, |_| PEN.with(|p| p.get()));
    let v = VIEW.with(|v| v.get());
    let (x, y) = (x + v.0 as f64, y + v.1 as f64);
    let dice = || SPARK_DICE.with(|d| { d.set(d.get().wrapping_mul(1664525).wrapping_add(1013904223)); (d.get() >> 8) as f64 / 16777216.0 });
    SPARKS.with(|s| {
        let mut s = s.borrow_mut();
        for _ in 0..18 {
            let (turn, fast) = (dice() * 6.2832, 1.0 + dice() * 4.0);
            s.push(([x, y, turn.cos() * fast, turn.sin() * fast, 0.7 + dice() * 0.3], c));
        }
        let extra = s.len().saturating_sub(600);
        s.drain(..extra);
    });
}
fn draw_sparks(line: usize) {
    let mut all = SPARKS.with(|s| std::mem::take(&mut *s.borrow_mut()));
    if all.is_empty() {
        return;
    }
    let was = PEN.with(|p| p.get());
    for (p, c) in all.iter_mut() {
        PEN.with(|x| x.set(*c));
        w_circle(p[0], p[1], 1.0 + p[4] * 3.0, line);
        p[0] += p[2];
        p[1] += p[3];
        p[3] += 0.12;
        p[4] -= 0.03;
    }
    PEN.with(|x| x.set(was));
    all.retain(|p| p.0[4] > 0.0);
    SPARKS.with(|s| *s.borrow_mut() = all);
}
fn w_box(x: f64, y: f64, bw: f64, bh: f64, line: usize) {
    with_win(line, |w| unsafe {
        paint(w, 1, |dc| {
            Rectangle(dc, x as i32, y as i32, (x + bw) as i32, (y + bh) as i32);
        })
    })
}
fn w_line(x1: f64, y1: f64, x2: f64, y2: f64, line: usize) {
    with_win(line, |w| unsafe {
        paint(w, 3, |dc| {
            MoveToEx(dc, x1 as i32, y1 as i32, std::ptr::null_mut());
            LineTo(dc, x2 as i32, y2 as i32);
        })
    })
}
fn w_write(x: f64, y: f64, s: String, line: usize) {
    with_win(line, |w| unsafe {
        flush3d(w);
        SetTextColor(w.mem, PEN.with(|p| p.get()));
        let t: Vec<u16> = s.encode_utf16().collect();
        TextOutW(w.mem, x as i32, y as i32, t.as_ptr(), t.len() as i32);
    })
}
fn w_clear() {
    w_follow_off();
    let open = WIN.with(|x| {
        if let Some(w) = x.borrow().as_ref() {
            CUBES.with(|c| c.borrow_mut().clear());
            SHAPES.with(|c| c.borrow_mut().clear());
            SPIN.with(|s| s.set([0.0; 2]));
            unsafe { PatBlt(w.mem, 0, 0, w.w, w.h, 0x00000042) };
            true
        } else {
            false
        }
    });
    if !open {
        term_clear();
    }
}
fn w_show(line: usize) {
    flush_out();
    w_follow_off();
    draw_sparks(line);
    with_win(line, |w| unsafe {
        flush3d(w);
        BitBlt(w.dc, 0, 0, w.w, w.h, w.mem, 0, 0, 0x00CC0020);
        let frame = std::time::Duration::from_millis(16);
        let el = w.last.elapsed();
        if el < frame {
            std::thread::sleep(frame - el);
        }
        w.last = std::time::Instant::now();
    });
    pump();
}
fn focused(line: usize) -> bool {
    let h = with_win(line, |w| w.hwnd);
    unsafe { GetForegroundWindow() == h }
}
fn w_key(name: String, line: usize) -> bool {
    let n = name.trim().to_lowercase();
    let vk = match n.as_str() {
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "space" => 0x20,
        "enter" => 0x0D,
        "escape" | "esc" => 0x1B,
        "shift" => 0x10,
        s if s.len() == 1 && s.chars().all(|c| c.is_ascii_alphanumeric()) => s.to_ascii_uppercase().as_bytes()[0] as i32,
        _ => die(line, format!("I don't know the key \"{}\".", name), "use a letter like \"a\", a digit, or: left, right, up, down, space, enter, escape, shift"),
    };
    focused(line) && (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0
}
fn mouse(line: usize) -> (f64, f64) {
    let h = with_win(line, |w| w.hwnd);
    let mut p = Pt { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut p);
        ScreenToClient(h, &mut p);
    }
    (p.x as f64, p.y as f64)
}
fn w_mousex(line: usize) -> f64 {
    mouse(line).0
}
fn w_mousey(line: usize) -> f64 {
    mouse(line).1
}
fn w_rclick(line: usize) -> bool {
    focused(line) && (unsafe { GetAsyncKeyState(0x02) } as u16 & 0x8000) != 0
}
fn w_click(line: usize) -> bool {
    focused(line) && (unsafe { GetAsyncKeyState(0x01) } as u16 & 0x8000) != 0
}
// end of each turn of the main loop: show the picture, then wipe it for the next one
fn w_frame(line: usize) {
    if WIN.with(|x| x.borrow().is_some()) {
        w_show(line);
        w_clear();
    }
}
// when the program ends, keep the picture up until the window is closed
fn w_finish() {
    if WIN.with(|x| x.borrow().is_some()) {
        loop {
            w_show(0);
        }
    }
}

// ---- 3D: camera + cubes. Cubes are collected, then drawn all at once with a depth buffer ----
thread_local! {
    static CAM: Cell<[f64; 5]> = Cell::new([0.0; 5]);
    static CUBES: RefCell<Vec<(i32, i32, i32, u32)>> = RefCell::new(Vec::new());
    static ZB: RefCell<Vec<f32>> = RefCell::new(Vec::new());
}
thread_local! {
    static SHAPES: RefCell<Vec<Shape>> = RefCell::new(Vec::new());
    static SPIN: Cell<[f64; 2]> = Cell::new([0.0; 2]);
    static LIGHT: Cell<Option<[f64; 3]>> = Cell::new(None);
    static FOG: Cell<Option<(f64, f64)>> = Cell::new(None);
    static MESHES: RefCell<std::collections::HashMap<&'static str, std::rc::Rc<Vec<[[f64; 3]; 4]>>>> = RefCell::new(std::collections::HashMap::new());
}
// ball, block, cone, tube
#[derive(Clone)]
struct Shape {
    kind: &'static str,
    at: [f64; 3],
    size: [f64; 3],
    spin: [f64; 2],
    col: u32,
}
fn shape(kind: &'static str, at: [f64; 3], size: [f64; 3], line: usize) {
    with_win(line, |_| ());
    if at.iter().chain(&size).all(|x| x.is_finite()) {
        let col = PEN.with(|p| p.get());
        SHAPES.with(|s| s.borrow_mut().push(Shape { kind, at, size: size.map(f64::abs), spin: SPIN.with(|s| s.get()), col }));
    }
}
fn w_ball(x: f64, y: f64, z: f64, s: f64, line: usize) { shape("ball", [x, y, z], [s, s, s], line) }
fn w_block(x: f64, y: f64, z: f64, w: f64, h: f64, d: f64, line: usize) { shape("block", [x, y, z], [w, h, d], line) }
fn w_cone(x: f64, y: f64, z: f64, s: f64, h: f64, line: usize) { shape("cone", [x, y, z], [s, h, s], line) }
fn w_tube(x: f64, y: f64, z: f64, s: f64, h: f64, line: usize) { shape("tube", [x, y, z], [s, h, s], line) }
fn w_spin(turn: f64, tilt: f64, line: usize) {
    with_win(line, |_| ());
    SPIN.with(|s| s.set([turn, tilt]));
}
fn w_light(x: f64, y: f64, z: f64, line: usize) {
    with_win(line, |_| ());
    LIGHT.with(|l| l.set(Some([x, y, z])));
}
fn w_fog(a: f64, b: f64, line: usize) {
    with_win(line, |_| ());
    if !(a >= 0.0 && b > a) {
        die(line, "`fog` needs where it starts, then where it hides everything.".to_string(), "the second number must be bigger, like: fog 20 80");
    }
    FOG.with(|f| f.set(Some((a, b))));
}
// triangles of a shape of size 1: three corners and which way it faces
fn mesh(kind: &'static str) -> std::rc::Rc<Vec<[[f64; 3]; 4]>> {
    if let Some(m) = MESHES.with(|m| m.borrow().get(kind).cloned()) {
        return m;
    }
    let mut v: Vec<[[f64; 3]; 4]> = Vec::new();
    let s = 24;
    let around = |i: usize| { let t = i as f64 / s as f64 * std::f64::consts::TAU; (t.cos(), t.sin()) };
    let mid = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0, (a[2] + b[2] + c[2]) / 3.0];
    match kind {
        "block" => {
            for k in 0..6usize {
                let (ax, side) = (k / 2, if k % 2 == 0 { 0.5 } else { -0.5 });
                let p: Vec<[f64; 3]> = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].iter().map(|&(a, b)| { let mut c = [0.0; 3]; c[ax] = side; c[(ax + 1) % 3] = a; c[(ax + 2) % 3] = b; c }).collect();
                let mut n = [0.0; 3];
                n[ax] = side * 2.0;
                v.push([p[0], p[1], p[2], n]);
                v.push([p[0], p[2], p[3], n]);
            }
        }
        "ball" => {
            let r = 14;
            let at = |i: usize, j: usize| { let (c, s) = around(j); let t = i as f64 / r as f64 * std::f64::consts::PI; [t.sin() * c, t.cos(), t.sin() * s] };
            for i in 0..r {
                for j in 0..s {
                    let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                    v.push([a, b, c, mid(a, b, c)]);
                    v.push([a, c, d, mid(a, c, d)]);
                }
            }
        }
        _ => {
            let top = if kind == "tube" { 1.0 } else { 0.0 };
            for j in 0..s {
                let ((c, z), (c2, z2)) = (around(j), around(j + 1));
                let (a, b, d, e) = ([c, -0.5, z], [c2, -0.5, z2], [c * top, 0.5, z * top], [c2 * top, 0.5, z2 * top]);
                let n = [(c + c2) / 2.0, if top == 1.0 { 0.0 } else { 1.0 }, (z + z2) / 2.0];
                v.push([a, b, d, n]);
                if top == 1.0 {
                    v.push([b, e, d, n]);
                    v.push([[0.0, 0.5, 0.0], d, e, [0.0, 1.0, 0.0]]);
                }
                v.push([[0.0, -0.5, 0.0], a, b, [0.0, -1.0, 0.0]]);
            }
        }
    }
    let m = std::rc::Rc::new(v);
    MESHES.with(|x| x.borrow_mut().insert(kind, m.clone()));
    m
}

fn w_camera(x: f64, y: f64, z: f64, turn: f64, look: f64, line: usize) {
    with_win(line, |_| ());
    CAM.with(|c| c.set([x, y, z, turn, look.clamp(-89.0, 89.0)]));
}
fn w_cube(x: f64, y: f64, z: f64, line: usize) {
    with_win(line, |_| ());
    let c = PEN.with(|p| p.get());
    CUBES.with(|v| v.borrow_mut().push((x.floor() as i32, y.floor() as i32, z.floor() as i32, c)));
}

#[derive(Clone, Copy)]
struct V3 {
    x: f64,
    y: f64,
    z: f64,
    u: f64,
    v: f64,
}

fn flush3d(w: &mut Win) {
    let cubes = CUBES.with(|c| std::mem::take(&mut *c.borrow_mut()));
    let shapes = SHAPES.with(|c| std::mem::take(&mut *c.borrow_mut()));
    let fog = FOG.with(|f| f.get()).unwrap_or(if shapes.is_empty() { (8.0, 16.0) } else { (40.0, 120.0) });
    if (cubes.is_empty() && shapes.is_empty()) || w.px.is_null() {
        return;
    }
    unsafe { GdiFlush() };
    let (sw, sh) = (w.w as usize, w.h as usize);
    let px = unsafe { std::slice::from_raw_parts_mut(w.px, sw * sh) };
    let set: std::collections::HashSet<(i32, i32, i32)> = cubes.iter().map(|c| (c.0, c.1, c.2)).collect();
    let [cx, cy, cz, turn, look] = CAM.with(|c| c.get());
    let (syw, cyw) = turn.to_radians().sin_cos();
    let (sp, cp) = look.to_radians().sin_cos();
    let f = (sh as f64 / 2.0) / 35f64.to_radians().tan();
    let (hw, hh) = (sw as f64 / 2.0, sh as f64 / 2.0);
    let tanx = hw / f;
    let tany = hh / f;
    let tr = |x: f64, y: f64, z: f64| {
        let (x, y, z) = (x - cx, y - cy, z - cz);
        let x2 = x * cyw - z * syw;
        let z2 = x * syw + z * cyw;
        (x2, y * cp - z2 * sp, y * sp + z2 * cp)
    };
    // faces: +x -x +y -y +z -z
    const DIRS: [(i32, i32, i32); 6] = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)];
    const SHADE: [f64; 6] = [0.80, 0.80, 1.0, 0.5, 0.64, 0.64];
    const QUAD: [(f64, f64); 4] = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    ZB.with(|zb| {
        let mut zb = zb.borrow_mut();
        zb.clear();
        zb.resize(sw * sh, 0.0);
        for &(bx, by, bz, col) in &cubes {
            let (mx, my, mz) = tr(bx as f64 + 0.5, by as f64 + 0.5, bz as f64 + 0.5);
            if mz < -0.9 || mz > fog.1 + 1.0 {
                continue;
            }
            if mx.abs() > (mz + 1.8) * tanx || my.abs() > (mz + 1.8) * tany {
                continue;
            }
            let (r0, g0, b0) = ((col & 255) as f64, (col >> 8 & 255) as f64, (col >> 16 & 255) as f64);
            for k in 0..6 {
                let (nx, ny, nz) = DIRS[k];
                if set.contains(&(bx + nx, by + ny, bz + nz)) {
                    continue;
                }
                let (fx, fy, fz) = (bx as f64, by as f64, bz as f64);
                let facing = match k {
                    0 => cx > fx + 1.0,
                    1 => cx < fx,
                    2 => cy > fy + 1.0,
                    3 => cy < fy,
                    4 => cz > fz + 1.0,
                    _ => cz < fz,
                };
                if !facing {
                    continue;
                }
                let mut poly: Vec<V3> = Vec::with_capacity(8);
                for &(u, v) in &QUAD {
                    let side = if k % 2 == 0 { 1.0 } else { 0.0 };
                    let (x, y, z) = match k / 2 {
                        0 => (fx + side, fy + u, fz + v),
                        1 => (fx + u, fy + side, fz + v),
                        _ => (fx + u, fy + v, fz + side),
                    };
                    let (a, b, c) = tr(x, y, z);
                    poly.push(V3 { x: a, y: b, z: c, u, v });
                }
                // clip against the near plane
                const NEAR: f64 = 0.05;
                let mut out: Vec<V3> = Vec::with_capacity(8);
                for i in 0..poly.len() {
                    let a = poly[i];
                    let b = poly[(i + 1) % poly.len()];
                    if a.z >= NEAR {
                        out.push(a);
                    }
                    if (a.z >= NEAR) != (b.z >= NEAR) {
                        let t = (NEAR - a.z) / (b.z - a.z);
                        out.push(V3 { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t, z: NEAR, u: a.u + (b.u - a.u) * t, v: a.v + (b.v - a.v) * t });
                    }
                }
                if out.len() < 3 {
                    continue;
                }
                let s = SHADE[k];
                let base = [r0 * s, g0 * s, b0 * s];
                // screen x, y, 1/z, u/z, v/z
                let pts: Vec<[f64; 5]> = out.iter().map(|p| {
                    let iz = 1.0 / p.z;
                    [hw + p.x * iz * f, hh - p.y * iz * f, iz, p.u * iz, p.v * iz]
                }).collect();
                for i in 1..pts.len() - 1 {
                    raster(px, &mut zb, sw, sh, &pts[0], &pts[i], &pts[i + 1], base, fog);
                }
            }
        }
        for s in &shapes {
            let ((sa, ca), (st, ct)) = (s.spin[0].to_radians().sin_cos(), s.spin[1].to_radians().sin_cos());
            let turn = |p: [f64; 3]| {
                let (y, z) = (p[1] * ct - p[2] * st, p[1] * st + p[2] * ct);
                [p[0] * ca + z * sa, y, -p[0] * sa + z * ca]
            };
            let col = [(s.col & 255) as f64, (s.col >> 8 & 255) as f64, (s.col >> 16 & 255) as f64];
            for t in mesh(s.kind).iter() {
                let place = |p: [f64; 3]| {
                    let q = turn([p[0] * s.size[0], p[1] * s.size[1], p[2] * s.size[2]]);
                    [q[0] + s.at[0], q[1] + s.at[1], q[2] + s.at[2]]
                };
                let p = [place(t[0]), place(t[1]), place(t[2])];
                let n = turn([t[3][0] / s.size[0].max(1e-6), t[3][1] / s.size[1].max(1e-6), t[3][2] / s.size[2].max(1e-6)]);
                let c = [(p[0][0] + p[1][0] + p[2][0]) / 3.0, (p[0][1] + p[1][1] + p[2][1]) / 3.0, (p[0][2] + p[1][2] + p[2][2]) / 3.0];
                let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
                if dot(n, [cx - c[0], cy - c[1], cz - c[2]]) <= 0.0 {
                    continue;
                }
                let l = LIGHT.with(|l| l.get()).map_or([0.5, 0.8, -0.35], |l| [l[0] - c[0], l[1] - c[1], l[2] - c[2]]);
                let k = 0.35 + 0.65 * (dot(n, l) / (dot(n, n) * dot(l, l)).sqrt().max(1e-12)).max(0.0);
                const NEAR: f64 = 0.05;
                let v = p.map(|p| tr(p[0], p[1], p[2]));
                let mut pts: Vec<[f64; 5]> = Vec::with_capacity(4);
                let mut put = |x: f64, y: f64, z: f64| { let iz = 1.0 / z; pts.push([hw + x * iz * f, hh - y * iz * f, iz, 0.5 * iz, 0.5 * iz]) };
                for i in 0..3 {
                    let (a, b) = (v[i], v[(i + 1) % 3]);
                    if a.2 >= NEAR {
                        put(a.0, a.1, a.2);
                    }
                    if (a.2 >= NEAR) != (b.2 >= NEAR) {
                        let t = (NEAR - a.2) / (b.2 - a.2);
                        put(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, NEAR);
                    }
                }
                for i in 1..pts.len().max(1) - 1 {
                    raster(px, &mut zb, sw, sh, &pts[0], &pts[i], &pts[i + 1], col.map(|c| c * k), fog);
                }
            }
        }
    });
}

fn raster(px: &mut [u32], zb: &mut [f32], sw: usize, sh: usize, a: &[f64; 5], b: &[f64; 5], c: &[f64; 5], base: [f64; 3], fog_at: (f64, f64)) {
    let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if area.abs() < 1e-9 {
        return;
    }
    let minx = a[0].min(b[0]).min(c[0]).floor().max(0.0) as usize;
    let maxx = (a[0].max(b[0]).max(c[0]).ceil().min(sw as f64 - 1.0)).max(-1.0);
    let miny = a[1].min(b[1]).min(c[1]).floor().max(0.0) as usize;
    let maxy = (a[1].max(b[1]).max(c[1]).ceil().min(sh as f64 - 1.0)).max(-1.0);
    if maxx < 0.0 || maxy < 0.0 {
        return;
    }
    let (maxx, maxy) = (maxx as usize, maxy as usize);
    let inv = 1.0 / area;
    let sky = [120.0, 190.0, 250.0];
    for y in miny..=maxy {
        let py = y as f64 + 0.5;
        for x in minx..=maxx {
            let pxf = x as f64 + 0.5;
            let w0 = ((c[0] - b[0]) * (py - b[1]) - (c[1] - b[1]) * (pxf - b[0])) * inv;
            let w1 = ((a[0] - c[0]) * (py - c[1]) - (a[1] - c[1]) * (pxf - c[0])) * inv;
            let w2 = 1.0 - w0 - w1;
            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                continue;
            }
            let iz = w0 * a[2] + w1 * b[2] + w2 * c[2];
            let i = y * sw + x;
            if iz as f32 <= zb[i] {
                continue;
            }
            zb[i] = iz as f32;
            let z = 1.0 / iz;
            let u = (w0 * a[3] + w1 * b[3] + w2 * c[3]) * z;
            let v = (w0 * a[4] + w1 * b[4] + w2 * c[4]) * z;
            let e = u.min(1.0 - u).min(v).min(1.0 - v);
            let edge = if e < 0.04 { 0.72 } else { 1.0 };
            let fog = ((z - fog_at.0) / (fog_at.1 - fog_at.0)).clamp(0.0, 1.0);
            let r = base[0] * edge * (1.0 - fog) + sky[0] * fog;
            let g = base[1] * edge * (1.0 - fog) + sky[1] * fog;
            let bl = base[2] * edge * (1.0 - fog) + sky[2] * fog;
            px[i] = ((r as u32).min(255) << 16) | ((g as u32).min(255) << 8) | (bl as u32).min(255);
        }
    }
}
