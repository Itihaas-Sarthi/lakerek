// ---- game window on Linux (X11, which every desktop has, also the Wayland ones) and Mac (Cocoa) ----
// The picture is drawn here, in the program's own memory, and the system only shows it. So both look the same
struct Win {
    w: i32,
    h: i32,
    last: std::time::Instant,
    px: *mut u32,
    all: Vec<u32>,
    os: sys::Os,
}
type VoidP = *mut std::ffi::c_void;
fn draw_done() {}
// one dot, `much` of the way to the new colour. The pen is blue-green-red, the picture red-green-blue
fn dot(w: &mut Win, x: i32, y: i32, much: f64, c: u32) {
    if x < 0 || y < 0 || x >= w.w || y >= w.h || much <= 0.0 { return; }
    let p = &mut w.all[(y * w.w + x) as usize];
    let new = [c & 255, c >> 8 & 255, c >> 16 & 255];
    if much >= 1.0 {
        *p = new[0] << 16 | new[1] << 8 | new[2];
    } else {
        let old = [*p >> 16 & 255, *p >> 8 & 255, *p & 255];
        let m = |i: usize| (old[i] as f64 + (new[i] as f64 - old[i] as f64) * much) as u32;
        *p = m(0) << 16 | m(1) << 8 | m(2);
    }
}
// how far inside the shape each dot is says how much of the dot is covered, so edges are smooth
fn fill(line: usize, x0: f64, y0: f64, x1: f64, y1: f64, inside: impl Fn(f64, f64) -> f64) {
    let c = PEN.with(|p| p.get());
    let v = VIEW.with(|v| v.get());
    let (vx, vy) = (v.0 as f64, v.1 as f64);
    with_win(line, |w| {
        flush3d(w);
        if !(x0 + x1 + y0 + y1).is_finite() { return; }
        let (a, b) = (((x0 + vx).floor() - 1.0).max(0.0) as i32, ((x1 + vx).ceil() + 1.0).min(w.w as f64) as i32);
        for y in ((y0 + vy).floor() - 1.0).max(0.0) as i32..((y1 + vy).ceil() + 1.0).min(w.h as f64) as i32 {
            for x in a..b {
                dot(w, x, y, inside(x as f64 + 0.5 - vx, y as f64 + 0.5 - vy) + 0.5, c);
            }
        }
    })
}
fn w_circle(x: f64, y: f64, r: f64, line: usize) {
    fill(line, x - r, y - r, x + r, y + r, |a, b| r - (a - x).hypot(b - y));
}
fn w_box(x: f64, y: f64, w: f64, h: f64, line: usize) {
    let (x, y, x2, y2) = (x.min(x + w).trunc(), y.min(y + h).trunc(), x.max(x + w).trunc(), y.max(y + h).trunc());
    fill(line, x, y, x2, y2, |a, b| if a > x && b > y && a < x2 && b < y2 { 1.0 } else { -1.0 });
}
fn w_triangle(a: f64, b: f64, c: f64, d: f64, e: f64, f: f64, line: usize) {
    let turn = ((c - a) * (f - b) - (d - b) * (e - a)).signum();
    let side = move |x: f64, y: f64, x1: f64, y1: f64, x2: f64, y2: f64| ((x2 - x1) * (y - y1) - (y2 - y1) * (x - x1)) * turn / (x2 - x1).hypot(y2 - y1).max(1e-9);
    fill(line, a.min(c).min(e), b.min(d).min(f), a.max(c).max(e), b.max(d).max(f), |x, y| side(x, y, a, b, c, d).min(side(x, y, c, d, e, f)).min(side(x, y, e, f, a, b)));
}
fn w_line(x1: f64, y1: f64, x2: f64, y2: f64, line: usize) {
    let (dx, dy) = (x2 - x1, y2 - y1);
    let long = (dx * dx + dy * dy).max(1e-9);
    fill(line, x1.min(x2) - 2.0, y1.min(y2) - 2.0, x1.max(x2) + 2.0, y1.max(y2) + 2.0, |x, y| {
        let t = (((x - x1) * dx + (y - y1) * dy) / long).clamp(0.0, 1.0);
        1.5 - (x - x1 - dx * t).hypot(y - y1 - dy * t)
    });
}
fn w_write(x: f64, y: f64, s: String, line: usize) {
    let c = PEN.with(|p| p.get());
    let v = VIEW.with(|v| v.get());
    with_win(line, |w| {
        flush3d(w);
        sys::write(w, x as i32 + v.0, y as i32 + v.1, &s, c);
    })
}
fn w_follow(x: f64, y: f64, line: usize) {
    with_win(line, |w| VIEW.with(|o| o.set(((w.w as f64 / 2.0 - x).round() as i32, (w.h as f64 / 2.0 - y).round() as i32))))
}
fn w_follow_off() { VIEW.with(|v| v.set((0, 0))) }
fn w_clear() {
    w_follow_off();
    let open = WIN.with(|x| x.borrow_mut().as_mut().map(|w| w.all.fill(0)).is_some());
    if open {
        CUBES.with(|c| c.borrow_mut().clear());
        SHAPES.with(|c| c.borrow_mut().clear());
        SPIN.with(|s| s.set([0.0; 2]));
    } else {
        term_clear();
    }
}
fn w_window(w: f64, h: f64, title: String, line: usize) {
    if WIN.with(|x| x.borrow().is_some()) {
        die(line, "A window is already open.".to_string(), "only use window(...) once, before your loop.");
    }
    let (w, h) = (w.clamp(50.0, 16000.0) as i32, h.clamp(50.0, 16000.0) as i32);
    let mut all = vec![0u32; (w * h) as usize];
    let px = all.as_mut_ptr();
    let os = sys::open(w, h, &title, px).unwrap_or_else(|(why, fix)| die(line, why, fix));
    WIN.with(|x| *x.borrow_mut() = Some(Win { w, h, last: std::time::Instant::now(), px, all, os }));
}
fn w_show(line: usize) {
    flush_out();
    w_follow_off();
    draw_sparks(line);
    let closed = with_win(line, |w| {
        flush3d(w);
        // the picture in a file, for tests on a computer nobody looks at
        if let Ok(f) = std::env::var("LAKEREK_SHOT") { save_bmp(w, &f); }
        let closed = sys::show(w);
        let frame = std::time::Duration::from_millis(16);
        let el = w.last.elapsed();
        if el < frame { std::thread::sleep(frame - el); }
        w.last = std::time::Instant::now();
        closed
    });
    if closed {
        flush_out();
        last_words();
        std::process::exit(0);
    }
}
fn save_bmp(w: &Win, f: &str) {
    let mut o = b"BM".to_vec();
    let size = w.all.len() as u32 * 4;
    for n in [54 + size, 0, 54, 40, w.w as u32, (-w.h) as u32, 1 | 32 << 16, 0, size, 2835, 2835, 0, 0] { o.extend(n.to_le_bytes()); }
    for p in &w.all { o.extend((p | 0xff000000).to_le_bytes()); }
    let _ = std::fs::write(f, o);
}
fn w_key(name: String, line: usize) -> bool {
    let n = name.trim().to_lowercase();
    match sys::key_code(&n) {
        Some(k) => with_win(line, |w| sys::down(w, k)),
        None => die(line, format!("I don't know the key \"{}\".", name), "use a letter like \"a\", a digit, or: left, right, up, down, space, enter, escape, shift"),
    }
}
fn mouse(line: usize) -> (f64, f64) { with_win(line, |w| sys::mouse(w)) }
fn w_click(line: usize) -> bool { with_win(line, |w| sys::button(w, false)) }
fn w_rclick(line: usize) -> bool { with_win(line, |w| sys::button(w, true)) }

#[cfg(not(target_os = "macos"))]
mod sys {
    use super::{dot, VoidP as P, Win};
    use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, CString};
    extern "C" {
        #[link_name = "dlopen"]
        fn win_dlopen(n: *const c_char, f: c_int) -> P;
        #[link_name = "dlsym"]
        fn win_dlsym(m: P, n: *const c_char) -> P;
    }
    unsafe fn lib(names: &[&str]) -> P {
        names.iter().map(|n| { let n = CString::new(*n).unwrap(); win_dlopen(n.as_ptr(), 2) }).find(|p| !p.is_null()).unwrap_or(std::ptr::null_mut())
    }
    macro_rules! from { ($m:expr, $n:literal, $t:ty) => {{ let p = win_dlsym($m, concat!($n, "\0").as_ptr() as *const c_char); if p.is_null() { return None; } std::mem::transmute::<P, $t>(p) }}; }
    pub struct X {
        connect: unsafe extern "C" fn(*const c_char) -> P,
        screen: unsafe extern "C" fn(P) -> c_int,
        root: unsafe extern "C" fn(P, c_int) -> c_ulong,
        visual: unsafe extern "C" fn(P, c_int) -> P,
        depth: unsafe extern "C" fn(P, c_int) -> c_int,
        window: unsafe extern "C" fn(P, c_ulong, c_int, c_int, c_uint, c_uint, c_uint, c_ulong, c_ulong) -> c_ulong,
        name: unsafe extern "C" fn(P, c_ulong, *const c_char) -> c_int,
        atom: unsafe extern "C" fn(P, *const c_char, c_int) -> c_ulong,
        property: unsafe extern "C" fn(P, c_ulong, c_ulong, c_ulong, c_int, c_int, *const u8, c_int) -> c_int,
        protocols: unsafe extern "C" fn(P, c_ulong, *mut c_ulong, c_int) -> c_int,
        hints: unsafe extern "C" fn(P, c_ulong, *mut c_long),
        choose: unsafe extern "C" fn(P, c_ulong, c_long) -> c_int,
        map: unsafe extern "C" fn(P, c_ulong) -> c_int,
        gc: unsafe extern "C" fn(P, c_ulong, c_ulong, P) -> P,
        image: unsafe extern "C" fn(P, P, c_uint, c_int, c_int, *mut c_char, c_uint, c_uint, c_int, c_int) -> P,
        put: unsafe extern "C" fn(P, c_ulong, P, P, c_int, c_int, c_int, c_int, c_uint, c_uint) -> c_int,
        waiting: unsafe extern "C" fn(P) -> c_int,
        next: unsafe extern "C" fn(P, *mut c_long) -> c_int,
        keys: unsafe extern "C" fn(P, *mut u8) -> c_int,
        code: unsafe extern "C" fn(P, c_ulong) -> u8,
        pointer: unsafe extern "C" fn(P, c_ulong, *mut c_ulong, *mut c_ulong, *mut c_int, *mut c_int, *mut c_int, *mut c_int, *mut c_uint) -> c_int,
        sync: unsafe extern "C" fn(P, c_int) -> c_int,
    }
    unsafe fn load() -> Option<X> {
        let m = lib(&["libX11.so.6", "libX11.so"]);
        if m.is_null() { return None; }
        Some(X {
            connect: from!(m, "XOpenDisplay", _), screen: from!(m, "XDefaultScreen", _), root: from!(m, "XRootWindow", _), visual: from!(m, "XDefaultVisual", _), depth: from!(m, "XDefaultDepth", _),
            window: from!(m, "XCreateSimpleWindow", _), name: from!(m, "XStoreName", _), atom: from!(m, "XInternAtom", _), property: from!(m, "XChangeProperty", _), protocols: from!(m, "XSetWMProtocols", _),
            hints: from!(m, "XSetWMNormalHints", _), choose: from!(m, "XSelectInput", _), map: from!(m, "XMapWindow", _), gc: from!(m, "XCreateGC", _), image: from!(m, "XCreateImage", _), put: from!(m, "XPutImage", _),
            waiting: from!(m, "XPending", _), next: from!(m, "XNextEvent", _), keys: from!(m, "XQueryKeymap", _), code: from!(m, "XKeysymToKeycode", _), pointer: from!(m, "XQueryPointer", _), sync: from!(m, "XSync", _),
        })
    }
    pub struct Os { x: X, d: P, win: c_ulong, gc: P, image: P, bye: c_ulong, front: bool, letters: Option<Letters> }
    pub fn open(w: i32, h: i32, title: &str, px: *mut u32) -> Result<Os, (String, &'static str)> {
        unsafe {
            let x = load().ok_or(("This computer can't show windows: it doesn't have X11.".to_string(), "on Ubuntu or Debian:  sudo apt install libx11-6 libfreetype6 . Or make a page instead:  lakerek web file.lak"))?;
            let d = (x.connect)(std::ptr::null());
            if d.is_null() { return Err(("I couldn't find a screen to open the window on.".into(), "run it on a computer with a desktop. Or make a page instead:  lakerek web file.lak")); }
            let s = (x.screen)(d);
            let root = (x.root)(d, s);
            let win = (x.window)(d, root, 0, 0, w as c_uint, h as c_uint, 0, 0, 0);
            let t = CString::new(title.replace('\0', "")).unwrap();
            (x.name)(d, win, t.as_ptr());
            let atom = |n: &str| { let n = CString::new(n).unwrap(); (x.atom)(d, n.as_ptr(), 0) };
            // the title once more, so every alphabet comes out right
            (x.property)(d, win, atom("_NET_WM_NAME"), atom("UTF8_STRING"), 8, 0, title.as_ptr(), title.len() as c_int);
            let mut bye = atom("WM_DELETE_WINDOW");
            (x.protocols)(d, win, &mut bye, 1);
            // XSizeHints: the smallest and biggest size are the same
            let mut size = [0 as c_long; 16];
            size[0] = 16 | 32;
            let ints = size.as_mut_ptr().add(1) as *mut c_int;
            for (i, v) in [(4, w), (5, h), (6, w), (7, h)] { *ints.add(i) = v; }
            (x.hints)(d, win, size.as_mut_ptr());
            (x.choose)(d, win, 1 << 15 | 1 << 21); // when it has to be drawn again, and when it comes to the front
            (x.map)(d, win);
            let gc = (x.gc)(d, win, 0, std::ptr::null_mut());
            let image = (x.image)(d, (x.visual)(d, s), (x.depth)(d, s) as c_uint, 2, 0, px as *mut c_char, w as c_uint, h as c_uint, 32, 0);
            if image.is_null() { return Err(("This screen shows too few colours.".into(), "use a desktop with millions of colours (24 bits).")); }
            let mut o = Os { x, d, win, gc, image, bye, front: false, letters: Letters::load() };
            events(&mut o);
            Ok(o)
        }
    }
    unsafe fn events(o: &mut Os) -> bool {
        let mut closed = false;
        while (o.x.waiting)(o.d) > 0 {
            let mut e = [0 as c_long; 24];
            (o.x.next)(o.d, e.as_mut_ptr());
            match *(e.as_ptr() as *const c_int) {
                9 => o.front = true,
                10 => o.front = false,
                33 if e[7] as c_ulong == o.bye => closed = true,
                _ => {}
            }
        }
        closed
    }
    pub fn show(w: &mut Win) -> bool {
        unsafe {
            let o = &mut w.os;
            (o.x.put)(o.d, o.win, o.gc, o.image, 0, 0, 0, 0, w.w as c_uint, w.h as c_uint);
            (o.x.sync)(o.d, 0);
            events(o)
        }
    }
    pub fn key_code(n: &str) -> Option<u32> {
        Some(match n {
            "left" => 0xff51, "up" => 0xff52, "right" => 0xff53, "down" => 0xff54, "space" => 0x20, "enter" => 0xff0d, "escape" | "esc" => 0xff1b, "shift" => 0xffe1,
            s if s.len() == 1 && s.as_bytes()[0].is_ascii_alphanumeric() => s.as_bytes()[0] as u32,
            _ => return None,
        })
    }
    pub fn down(w: &mut Win, k: u32) -> bool {
        let o = &w.os;
        if !o.front { return false; }
        let mut all = [0u8; 32];
        unsafe {
            (o.x.keys)(o.d, all.as_mut_ptr());
            let is = |k: u32| { let c = (o.x.code)(o.d, k as c_ulong) as usize; c > 0 && all[c / 8] >> (c % 8) & 1 == 1 };
            is(k) || k == 0xffe1 && is(0xffe2) || k == 0xff0d && is(0xff8d)
        }
    }
    unsafe fn pointer(o: &Os) -> (f64, f64, c_uint) {
        let (mut r, mut c, mut a, mut b, mut x, mut y, mut m) = (0, 0, 0, 0, 0, 0, 0);
        (o.x.pointer)(o.d, o.win, &mut r, &mut c, &mut a, &mut b, &mut x, &mut y, &mut m);
        (x as f64, y as f64, m)
    }
    pub fn mouse(w: &mut Win) -> (f64, f64) { let p = unsafe { pointer(&w.os) }; (p.0, p.1) }
    pub fn button(w: &mut Win, right: bool) -> bool { w.os.front && unsafe { pointer(&w.os) }.2 >> (if right { 10 } else { 8 }) & 1 == 1 }

    // letters come from FreeType, which draws them on every Linux desktop
    pub struct Letters { face: P, get: unsafe extern "C" fn(P, c_ulong, i32) -> c_int }
    impl Letters {
        fn load() -> Option<Letters> {
            unsafe {
                let m = lib(&["libfreetype.so.6", "libfreetype.so"]);
                if m.is_null() { return None; }
                let start: unsafe extern "C" fn(*mut P) -> c_int = from!(m, "FT_Init_FreeType", _);
                let open: unsafe extern "C" fn(P, *const c_char, c_long, *mut P) -> c_int = from!(m, "FT_New_Face", _);
                let size: unsafe extern "C" fn(P, c_uint, c_uint) -> c_int = from!(m, "FT_Set_Pixel_Sizes", _);
                let get: unsafe extern "C" fn(P, c_ulong, i32) -> c_int = from!(m, "FT_Load_Char", _);
                let mut ft: P = std::ptr::null_mut();
                if start(&mut ft) != 0 { return None; }
                let asked = std::process::Command::new("fc-match").args(["-f", "%{file}", "sans:bold"]).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
                for f in [asked.as_str(), "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans-Bold.ttf", "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf", "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf", "/usr/share/fonts/liberation-sans/LiberationSans-Bold.ttf"] {
                    if !std::path::Path::new(f).is_file() { continue; }
                    let Ok(f) = CString::new(f) else { continue };
                    let mut face: P = std::ptr::null_mut();
                    if open(ft, f.as_ptr(), 0, &mut face) == 0 && size(face, 0, 16) == 0 { return Some(Letters { face, get }); }
                }
                None
            }
        }
    }
    pub fn write(w: &mut Win, x: i32, y: i32, s: &str, c: u32) {
        let Some((face, get)) = w.os.letters.as_ref().map(|l| (l.face, l.get)) else { return super::plain_letters(w, x, y, s, c) };
        let mut x = x;
        for ch in s.chars() {
            unsafe {
                if get(face, ch as c_ulong, 4) != 0 { continue; }
                // the places of these in FT_FaceRec and FT_GlyphSlotRec haven't changed since FreeType 2.0 (64 bits)
                let g = *(face.add(152) as *const P);
                let int = |at: usize| *(g.add(at) as *const c_int);
                let (rows, wide, pitch, left, top) = (int(152), int(156), int(160), int(192), int(196));
                let dots = *(g.add(168) as *const *const u8);
                if !dots.is_null() && *(g.add(178) as *const u8) == 2 {
                    for r in 0..rows {
                        for k in 0..wide {
                            dot(w, x + left + k, y + 18 - top + r, *dots.offset((r * pitch + k) as isize) as f64 / 255.0, c);
                        }
                    }
                }
                x += (*(g.add(128) as *const c_long) >> 6) as i32;
            }
        }
    }
}

// letters of 5 by 7 dots, for a computer without any letters of its own
#[cfg(not(target_os = "macos"))]
fn plain_letters(w: &mut Win, x: i32, y: i32, s: &str, c: u32) {
    const DOTS: &[u8] = b"\x00\x00\x00\x00\x00\x00\x00\x5f\x00\x00\x00\x07\x00\x07\x00\x14\x7f\x14\x7f\x14\x24\x2a\x7f\x2a\x12\x23\x13\x08\x64\x62\x36\x49\x56\x20\x50\x00\x08\x07\x03\x00\x00\x1c\x22\x41\x00\x00\x41\x22\x1c\x00\x2a\x1c\x7f\x1c\x2a\x08\x08\x3e\x08\x08\x00\x80\x70\x30\x00\x08\x08\x08\x08\x08\x00\x00\x60\x60\x00\x20\x10\x08\x04\x02\x3e\x51\x49\x45\x3e\x00\x42\x7f\x40\x00\x72\x49\x49\x49\x46\x21\x41\x49\x4d\x33\x18\x14\x12\x7f\x10\x27\x45\x45\x45\x39\x3c\x4a\x49\x49\x31\x41\x21\x11\x09\x07\x36\x49\x49\x49\x36\x46\x49\x49\x29\x1e\x00\x00\x14\x00\x00\x00\x40\x34\x00\x00\x00\x08\x14\x22\x41\x14\x14\x14\x14\x14\x00\x41\x22\x14\x08\x02\x01\x59\x09\x06\x3e\x41\x5d\x59\x4e\x7c\x12\x11\x12\x7c\x7f\x49\x49\x49\x36\x3e\x41\x41\x41\x22\x7f\x41\x41\x41\x3e\x7f\x49\x49\x49\x41\x7f\x09\x09\x09\x01\x3e\x41\x41\x51\x73\x7f\x08\x08\x08\x7f\x00\x41\x7f\x41\x00\x20\x40\x41\x3f\x01\x7f\x08\x14\x22\x41\x7f\x40\x40\x40\x40\x7f\x02\x1c\x02\x7f\x7f\x04\x08\x10\x7f\x3e\x41\x41\x41\x3e\x7f\x09\x09\x09\x06\x3e\x41\x51\x21\x5e\x7f\x09\x19\x29\x46\x26\x49\x49\x49\x32\x03\x01\x7f\x01\x03\x3f\x40\x40\x40\x3f\x1f\x20\x40\x20\x1f\x3f\x40\x38\x40\x3f\x63\x14\x08\x14\x63\x03\x04\x78\x04\x03\x61\x59\x49\x4d\x43\x00\x7f\x41\x41\x41\x02\x04\x08\x10\x20\x00\x41\x41\x41\x7f\x04\x02\x01\x02\x04\x40\x40\x40\x40\x40\x00\x03\x07\x08\x00\x20\x54\x54\x78\x40\x7f\x28\x44\x44\x38\x38\x44\x44\x44\x28\x38\x44\x44\x28\x7f\x38\x54\x54\x54\x18\x00\x08\x7e\x09\x02\x18\xa4\xa4\x9c\x78\x7f\x08\x04\x04\x78\x00\x44\x7d\x40\x00\x20\x40\x40\x3d\x00\x7f\x10\x28\x44\x00\x00\x41\x7f\x40\x00\x7c\x04\x78\x04\x78\x7c\x08\x04\x04\x78\x38\x44\x44\x44\x38\xfc\x18\x24\x24\x18\x18\x24\x24\x18\xfc\x7c\x08\x04\x04\x08\x48\x54\x54\x54\x24\x04\x04\x3f\x44\x24\x3c\x40\x40\x20\x7c\x1c\x20\x40\x20\x1c\x3c\x40\x30\x40\x3c\x44\x28\x10\x28\x44\x4c\x90\x90\x90\x7c\x44\x64\x54\x4c\x44\x00\x08\x36\x41\x00\x00\x00\x77\x00\x00\x00\x41\x36\x08\x00\x02\x01\x02\x04\x02";
    for (i, ch) in s.chars().enumerate() {
        let k = if (' '..='~').contains(&ch) { ch as usize - 32 } else { '?' as usize - 32 };
        for col in 0..5 {
            for row in 0..8 {
                if DOTS[k * 5 + col] >> row & 1 == 1 {
                    for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] { dot(w, x + i as i32 * 12 + col as i32 * 2 + a, y + 4 + row * 2 + b, 1.0, c); }
                }
            }
        }
    }
}
#[cfg(not(target_os = "macos"))]
fn window_main(f: fn()) {
    let ok = std::thread::Builder::new().stack_size(256 << 20).spawn(move || { stack_room(256 << 20); f() }).map_or(true, |t| t.join().is_ok());
    if !ok { std::process::exit(1); }
}

// On a Mac only the main thread may look after a window. The program runs beside it, and hands over each finished picture
#[cfg(target_os = "macos")]
fn window_main(f: fn()) {
    std::thread::Builder::new().stack_size(256 << 20).spawn(move || {
        stack_room(256 << 20);
        let ok = std::panic::catch_unwind(f).is_ok();
        flush_out();
        std::process::exit(if ok { 0 } else { 1 });
    }).expect("a thread");
    sys::look_after();
}
#[cfg(target_os = "macos")]
mod sys {
    use super::{VoidP as P, Win};
    use std::ffi::{c_char, CString};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
    use std::sync::Mutex;
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Two(f64, f64);
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Four(f64, f64, f64, f64);
    #[link(name = "objc")]
    extern "C" {
        fn objc_getClass(n: *const c_char) -> P;
        fn sel_registerName(n: *const c_char) -> P;
        fn objc_msgSend();
    }
    #[link(name = "AppKit", kind = "framework")]
    extern "C" { static NSDefaultRunLoopMode: P; }
    #[link(name = "QuartzCore", kind = "framework")]
    extern "C" {}
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(p: P);
        fn CFStringCreateWithBytes(a: P, b: *const u8, n: isize, enc: u32, ext: u8) -> P;
        fn CFDictionaryCreate(a: P, k: *const P, v: *const P, n: isize, kc: *const u8, vc: *const u8) -> P;
        fn CFAttributedStringCreate(a: P, s: P, d: P) -> P;
        static kCFTypeDictionaryKeyCallBacks: u8;
        static kCFTypeDictionaryValueCallBacks: u8;
    }
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGColorSpaceCreateDeviceRGB() -> P;
        fn CGBitmapContextCreate(d: P, w: usize, h: usize, bits: usize, row: usize, space: P, info: u32) -> P;
        fn CGBitmapContextCreateImage(c: P) -> P;
        fn CGContextSetRGBFillColor(c: P, r: f64, g: f64, b: f64, a: f64);
        fn CGContextSetTextPosition(c: P, x: f64, y: f64);
    }
    #[link(name = "CoreText", kind = "framework")]
    extern "C" {
        fn CTFontCreateWithName(n: P, size: f64, m: P) -> P;
        fn CTLineCreateWithAttributedString(s: P) -> P;
        fn CTLineDraw(l: P, c: P);
        static kCTFontAttributeName: P;
        static kCTForegroundColorFromContextAttributeName: P;
        static kCFBooleanTrue: P;
    }
    // tells an object to do something:  say!(window, "center" => P)
    macro_rules! say {
        ($o:expr, $m:literal $(, $a:expr => $t:ty)* ; $r:ty) => {{
            let f: unsafe extern "C" fn(P, P $(, $t)*) -> $r = std::mem::transmute(objc_msgSend as *const ());
            f($o, sel_registerName(concat!($m, "\0").as_ptr() as *const c_char) $(, $a)*)
        }};
    }
    unsafe fn class(n: &str) -> P { let n = CString::new(n).unwrap(); objc_getClass(n.as_ptr()) }
    unsafe fn text(s: &str) -> P { CFStringCreateWithBytes(std::ptr::null_mut(), s.as_ptr(), s.len() as isize, 0x08000100, 0) }

    // what the two threads tell each other
    struct Ask { w: i32, h: i32, title: String }
    static ASK: Mutex<Option<Ask>> = Mutex::new(None);
    static OPEN: AtomicBool = AtomicBool::new(false);
    static CLOSED: AtomicBool = AtomicBool::new(false);
    static PICTURE: Mutex<usize> = Mutex::new(0); // the newest picture that isn't on the screen yet
    static KEYS: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];
    static MOUSE: Mutex<(f64, f64, u64)> = Mutex::new((0.0, 0.0, 0));

    pub fn look_after() -> ! {
        unsafe {
            let ask = loop {
                if let Some(a) = ASK.lock().unwrap().take() { break a; }
                std::thread::sleep(std::time::Duration::from_millis(5));
            };
            let pool = || say!(say!(class("NSAutoreleasePool"), "alloc"; P), "init"; P);
            let first = pool();
            let app = say!(class("NSApplication"), "sharedApplication"; P);
            say!(app, "setActivationPolicy:", 0 => isize; bool);
            say!(app, "finishLaunching"; ());
            let win = say!(class("NSWindow"), "alloc"; P);
            // a title bar, a close button and a minimise button
            let win = say!(win, "initWithContentRect:styleMask:backing:defer:", Four(0.0, 0.0, ask.w as f64, ask.h as f64) => Four, 7 => usize, 2 => usize, 0 => i8; P);
            say!(win, "setReleasedWhenClosed:", 0 => i8; ());
            say!(win, "setTitle:", text(&ask.title) => P; ());
            say!(win, "center"; ());
            let view = say!(win, "contentView"; P);
            say!(view, "setWantsLayer:", 1 => i8; ());
            let layer = say!(view, "layer"; P);
            say!(win, "makeKeyAndOrderFront:", std::ptr::null_mut() => P; ());
            say!(app, "activateIgnoringOtherApps:", 1 => i8; ());
            say!(first, "drain"; ());
            OPEN.store(true, SeqCst);
            loop {
                let p = pool();
                let until = say!(class("NSDate"), "dateWithTimeIntervalSinceNow:", 0.004 => f64; P);
                let e = say!(app, "nextEventMatchingMask:untilDate:inMode:dequeue:", usize::MAX => usize, until => P, NSDefaultRunLoopMode => P, 1 => i8; P);
                if !e.is_null() {
                    let kind = say!(e, "type"; usize);
                    match kind {
                        10 | 11 => {
                            let k = say!(e, "keyCode"; u16) as usize;
                            if k < 128 { if kind == 10 { KEYS[k / 64].fetch_or(1 << (k % 64), SeqCst); } else { KEYS[k / 64].fetch_and(!(1 << (k % 64)), SeqCst); } }
                        }
                        12 => {
                            let on = say!(e, "modifierFlags"; usize) >> 17 & 1 == 1;
                            if on { KEYS[0].fetch_or(1 << 56, SeqCst); } else { KEYS[0].fetch_and(!(1 << 56), SeqCst); }
                        }
                        _ => {}
                    }
                    // a key the program reads mustn't make the Mac beep
                    if kind != 10 && kind != 11 { say!(app, "sendEvent:", e => P; ()); }
                }
                let front = say!(win, "isKeyWindow"; bool);
                if !front { KEYS[0].store(0, SeqCst); KEYS[1].store(0, SeqCst); }
                let at = say!(win, "mouseLocationOutsideOfEventStream"; Two);
                let held = if front { say!(class("NSEvent"), "pressedMouseButtons"; usize) as u64 } else { 0 };
                *MOUSE.lock().unwrap() = (at.0, ask.h as f64 - at.1, held);
                let new = std::mem::take(&mut *PICTURE.lock().unwrap()) as P;
                if !new.is_null() {
                    say!(class("CATransaction"), "begin"; ());
                    say!(class("CATransaction"), "setDisableActions:", 1 => i8; ());
                    say!(layer, "setContents:", new => P; ());
                    say!(class("CATransaction"), "commit"; ());
                    say!(class("CATransaction"), "flush"; ());
                    CFRelease(new);
                }
                if !say!(win, "isVisible"; bool) && !say!(win, "isMiniaturized"; bool) { CLOSED.store(true, SeqCst); }
                say!(p, "drain"; ());
            }
        }
    }
    pub struct Os { draw: P, font: P }
    pub fn open(w: i32, h: i32, title: &str, px: *mut u32) -> Result<Os, (String, &'static str)> {
        *ASK.lock().unwrap() = Some(Ask { w, h, title: title.to_string() });
        for _ in 0..1000 {
            if OPEN.load(SeqCst) { break; }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        unsafe {
            let space = CGColorSpaceCreateDeviceRGB();
            // 32 bits, blue first, the last 8 not used
            let draw = CGBitmapContextCreate(px as P, w as usize, h as usize, 8, w as usize * 4, space, 2 << 12 | 6);
            if draw.is_null() || !OPEN.load(SeqCst) { return Err(("I couldn't open a window.".into(), "run it on a Mac with a screen, not over ssh.")); }
            let name = text("HelveticaNeue-Bold");
            Ok(Os { draw, font: CTFontCreateWithName(name, 16.0, std::ptr::null_mut()) })
        }
    }
    pub fn show(w: &mut Win) -> bool {
        unsafe {
            let new = CGBitmapContextCreateImage(w.os.draw) as usize;
            let old = std::mem::replace(&mut *PICTURE.lock().unwrap(), new) as P;
            if !old.is_null() { CFRelease(old); }
        }
        CLOSED.load(SeqCst)
    }
    pub fn write(w: &mut Win, x: i32, y: i32, s: &str, c: u32) {
        unsafe {
            let none = std::ptr::null_mut();
            let (k, v) = ([kCTFontAttributeName, kCTForegroundColorFromContextAttributeName], [w.os.font, kCFBooleanTrue]);
            let d = CFDictionaryCreate(none, k.as_ptr(), v.as_ptr(), 2, &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
            let t = text(s);
            let a = CFAttributedStringCreate(none, t, d);
            let l = CTLineCreateWithAttributedString(a);
            let part = |n: u32| (c >> n & 255) as f64 / 255.0;
            CGContextSetRGBFillColor(w.os.draw, part(0), part(8), part(16), 1.0);
            CGContextSetTextPosition(w.os.draw, x as f64, (w.h - y - 18) as f64);
            CTLineDraw(l, w.os.draw);
            for p in [l, a, t, d] { CFRelease(p); }
        }
    }
    pub fn key_code(n: &str) -> Option<u32> {
        const LETTERS: [u32; 26] = [0, 11, 8, 2, 14, 3, 5, 4, 34, 38, 40, 37, 46, 45, 31, 35, 12, 15, 1, 17, 32, 9, 13, 7, 16, 6];
        const DIGITS: [u32; 10] = [29, 18, 19, 20, 21, 23, 22, 26, 28, 25];
        Some(match n {
            "left" => 123, "right" => 124, "down" => 125, "up" => 126, "space" => 49, "enter" => 36, "escape" | "esc" => 53, "shift" => 56,
            s if s.len() == 1 => match s.as_bytes()[0] { b @ b'a'..=b'z' => LETTERS[(b - b'a') as usize], b @ b'0'..=b'9' => DIGITS[(b - b'0') as usize], _ => return None },
            _ => return None,
        })
    }
    pub fn down(_: &mut Win, k: u32) -> bool { KEYS[k as usize / 64].load(SeqCst) >> (k % 64) & 1 == 1 }
    pub fn mouse(_: &mut Win) -> (f64, f64) { let m = MOUSE.lock().unwrap(); (m.0, m.1) }
    pub fn button(_: &mut Win, right: bool) -> bool { MOUSE.lock().unwrap().2 >> right as u32 & 1 == 1 }
}
