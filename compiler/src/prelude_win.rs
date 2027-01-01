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
fn w_rclick(line: usize) -> bool {
    focused(line) && (unsafe { GetAsyncKeyState(0x02) } as u16 & 0x8000) != 0
}
fn w_click(line: usize) -> bool {
    focused(line) && (unsafe { GetAsyncKeyState(0x01) } as u16 & 0x8000) != 0
}
fn draw_done() { unsafe { GdiFlush() }; }
