// ---- files as raw bytes, folders, this computer, pipes and .dll files (only added when used) ----
fn read_bytes(p: &str, line: usize) -> Lst<f64> {
    match std::fs::read(p) {
        Ok(v) => newlst(v.into_iter().map(|b| b as f64).collect()),
        Err(_) => die(line, format!("I can't open \"{}\".", p), "check the file is there, like: if exists(\"photo.png\"), ..."),
    }
}
fn save_bytes(p: &str, l: &Lst<f64>, line: usize) {
    let mut out = Vec::with_capacity(l.borrow().len());
    for x in l.borrow().iter() {
        if *x < 0.0 || *x > 255.0 || x.fract() != 0.0 {
            die(line, format!("{} isn't a byte.", numtxt(*x)), "bytes are whole numbers from 0 to 255.");
        }
        out.push(*x as u8);
    }
    if let Some(d) = std::path::Path::new(p).parent() { let _ = std::fs::create_dir_all(d); }
    if std::fs::write(p, out).is_err() { die(line, format!("I can't write to \"{}\".", p), "check the file isn't open in another program."); }
}
fn is_folder(p: &str) -> bool { std::path::Path::new(p).is_dir() }
fn make_folder(p: &str, line: usize) {
    if std::fs::create_dir_all(p).is_err() { die(line, format!("I can't make the folder \"{}\".", p), "check the name, and that you're allowed to write there."); }
}
// only an empty one, so a wrong name can't take everything in it along
fn delete_folder(p: &str, line: usize) {
    let at = std::path::Path::new(p);
    if !at.exists() { die(line, format!("There's no folder called \"{}\" to delete.", p), "check the name, or ask first with  is_folder(...)."); }
    if !at.is_dir() { die(line, format!("\"{}\" is a file. `delete_folder` only deletes folders.", p), "for a file, use  delete_file(...)."); }
    if std::fs::read_dir(at).map_or(false, |mut d| d.next().is_some()) { die(line, format!("The folder \"{}\" isn't empty, so I left it alone.", p), "delete the files in it first, one by one, with  delete_file(...)."); }
    if std::fs::remove_dir(at).is_err() { die(line, format!("I can't delete the folder \"{}\".", p), "check it isn't open in another program."); }
}
fn move_file(a: &str, b: &str, line: usize) {
    if !std::path::Path::new(a).exists() { die(line, format!("There's no file called \"{}\" to move.", a), "check the name and the folder."); }
    if std::path::Path::new(b).exists() { die(line, format!("\"{}\" is already there.", b), "pick another name, or delete that one first."); }
    if let Some(d) = std::path::Path::new(b).parent() { let _ = std::fs::create_dir_all(d); }
    if std::fs::rename(a, b).is_err() { die(line, format!("I can't move \"{}\".", a), "check it isn't open in another program."); }
}
fn delete_file(p: &str, line: usize) {
    let x = std::path::Path::new(p);
    if x.is_dir() { die(line, format!("\"{}\" is a folder. `delete_file` only deletes files.", p), "write the name of one file."); }
    if x.exists() && std::fs::remove_file(x).is_err() { die(line, format!("I can't delete \"{}\".", p), "check it isn't open in another program."); }
}
fn file_age(p: &str, line: usize) -> f64 {
    match std::fs::metadata(p).and_then(|m| m.modified()) {
        Ok(t) => t.elapsed().map_or(0.0, |d| d.as_secs_f64()),
        Err(_) => die(line, format!("I can't find \"{}\".", p), "check the file is there first, with exists(...)."),
    }
}
fn computer(what: &str, line: usize) -> String {
    let var = |a: &str, b: &str| std::env::var(a).or_else(|_| std::env::var(b)).unwrap_or_default();
    match what {
        "cores" => std::thread::available_parallelism().map_or(1, |n| n.get()).to_string(),
        "system" => match std::env::consts::OS { "windows" => "Windows", "macos" => "Mac", "linux" => "Linux", x => x }.to_string(),
        "name" => var("COMPUTERNAME", "HOSTNAME"),
        "user" => var("USERNAME", "USER"),
        "home" => var("USERPROFILE", "HOME"),
        "temp" => std::env::temp_dir().display().to_string(),
        "folder" => std::env::current_dir().map_or(String::new(), |d| d.display().to_string()),
        _ => die(line, format!("`computer` doesn't know \"{}\".", what), "use one of: cores, system, name, user, home, temp, folder"),
    }
}
// a queue with a name, that jobs made with `start` use to hand things to each other
static PIPES: std::sync::Mutex<Vec<(String, std::collections::VecDeque<String>)>> = std::sync::Mutex::new(Vec::new());
fn lw_pipe_put(n: &str, x: &str) {
    let mut p = PIPES.lock().unwrap();
    match p.iter_mut().find(|q| q.0 == n) {
        Some(q) => q.1.push_back(x.to_string()),
        None => p.push((n.to_string(), [x.to_string()].into())),
    }
}
fn lw_pipe_next(n: &str) -> String { PIPES.lock().unwrap().iter_mut().find(|q| q.0 == n).and_then(|q| q.1.pop_front()).unwrap_or_default() }
fn lw_pipe_size(n: &str) -> f64 { PIPES.lock().unwrap().iter().find(|q| q.0 == n).map_or(0.0, |q| q.1.len() as f64) }

enum LibArg { N(f64), T(String) }
#[cfg(windows)]
mod libs {
    #[link(name = "kernel32")]
    extern "system" {
        pub fn LoadLibraryW(n: *const u16) -> *mut std::ffi::c_void;
        pub fn GetProcAddress(m: *mut std::ffi::c_void, n: *const std::ffi::c_char) -> *mut std::ffi::c_void;
    }
    pub unsafe fn open(p: &str) -> *mut std::ffi::c_void {
        let w: Vec<u16> = p.encode_utf16().chain(std::iter::once(0)).collect();
        LoadLibraryW(w.as_ptr())
    }
    pub unsafe fn find(m: *mut std::ffi::c_void, n: &std::ffi::CStr) -> *mut std::ffi::c_void { GetProcAddress(m, n.as_ptr()) }
}
#[cfg(unix)]
mod libs {
    #[cfg_attr(target_os = "linux", link(name = "dl"))]
    extern "C" {
        fn dlopen(n: *const std::ffi::c_char, f: i32) -> *mut std::ffi::c_void;
        fn dlsym(m: *mut std::ffi::c_void, n: *const std::ffi::c_char) -> *mut std::ffi::c_void;
    }
    pub unsafe fn open(p: &str) -> *mut std::ffi::c_void { std::ffi::CString::new(p).map_or(std::ptr::null_mut(), |c| dlopen(c.as_ptr(), 2)) }
    pub unsafe fn find(m: *mut std::ffi::c_void, n: &std::ffi::CStr) -> *mut std::ffi::c_void { dlsym(m, n.as_ptr()) }
}
fn call_library(lib: &str, name: &str, args: Vec<LibArg>, line: usize) -> f64 {
    let mut keep: Vec<std::ffi::CString> = Vec::new();
    let mut v = [0usize; 8];
    if args.len() > 8 { die(line, "`call_library` can hand over at most 8 inputs.".into(), "use a C file for this one: import \"mine.c\""); }
    for (i, a) in args.into_iter().enumerate() {
        v[i] = match a {
            LibArg::N(x) => {
                if x.fract() != 0.0 { die(line, format!("`call_library` only takes whole numbers and text, not {}.", numtxt(x)), "use a C file for decimals: import \"mine.c\""); }
                x as i64 as usize
            }
            LibArg::T(t) => {
                keep.push(std::ffi::CString::new(t.replace('\0', "")).unwrap());
                keep.last().unwrap().as_ptr() as usize
            }
        };
    }
    unsafe {
        let m = libs::open(lib);
        if m.is_null() { die(line, format!("I can't open the library \"{}\".", lib), "check the name of the .dll file, and that it's for 64-bit programs."); }
        let f = libs::find(m, &std::ffi::CString::new(name).unwrap_or_default());
        if f.is_null() { die(line, format!("\"{}\" has nothing called `{}`.", lib, name), "check the spelling. Capital letters matter here."); }
        let f: extern "system" fn(usize, usize, usize, usize, usize, usize, usize, usize) -> usize = std::mem::transmute(f);
        f(v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7]) as i32 as f64
    }
}
