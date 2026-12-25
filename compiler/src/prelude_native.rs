
// ---- C and C++ files: the library is packed in this program, and put in the temp folder to be opened ----
fn native_text(t: &str) -> std::ffi::CString { std::ffi::CString::new(t.replace('\0', "")).unwrap() }
#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    #[link_name = "LoadLibraryW"]
    fn native_open(n: *const u16) -> *mut std::ffi::c_void;
    #[link_name = "GetProcAddress"]
    fn native_get(m: *mut std::ffi::c_void, n: *const u8) -> *mut std::ffi::c_void;
}
#[cfg(unix)]
#[cfg_attr(target_os = "linux", link(name = "dl"))]
extern "C" {
    #[link_name = "dlopen"]
    fn native_open(n: *const u8, f: i32) -> *mut std::ffi::c_void;
    #[link_name = "dlsym"]
    fn native_get(m: *mut std::ffi::c_void, n: *const u8) -> *mut std::ffi::c_void;
}
static NATIVE_OPEN: std::sync::Mutex<Vec<(usize, usize)>> = std::sync::Mutex::new(Vec::new());
fn native_find(k: usize, lib: &[u8], id: &str, end: &str, name: &[u8]) -> *mut std::ffi::c_void {
    let mut open = NATIVE_OPEN.lock().unwrap();
    let m = match open.iter().find(|x| x.0 == k) {
        Some(x) => x.1,
        None => {
            let dir = std::env::temp_dir().join("lakerek-libs");
            let _ = std::fs::create_dir_all(&dir);
            let p = dir.join(format!("{}.{}", id, end));
            // only trust a file that's exactly the one packed in here
            if std::fs::read(&p).map_or(true, |old| old != lib) {
                let t = dir.join(format!("{}-{}.tmp", id, std::process::id()));
                let ok = std::fs::write(&t, lib).is_ok() && std::fs::rename(&t, &p).is_ok();
                if !ok && std::fs::read(&p).map_or(true, |old| old != lib) {
                    die(0, "I couldn't unpack the C part of this program.".into(), "check there's space on the disk, and that the temp folder can be written to.");
                }
            }
            #[cfg(windows)]
            let m = unsafe {
                use std::os::windows::ffi::OsStrExt;
                let w: Vec<u16> = p.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
                native_open(w.as_ptr()) as usize
            };
            #[cfg(unix)]
            let m = unsafe {
                use std::os::unix::ffi::OsStrExt;
                let w: Vec<u8> = p.as_os_str().as_bytes().iter().copied().chain(std::iter::once(0)).collect();
                native_open(w.as_ptr(), 2) as usize
            };
            if m == 0 {
                die(0, "I couldn't open the C part of this program.".into(), "an antivirus can block it. Try again, or allow this program.");
            }
            open.push((k, m));
            m
        }
    };
    let f = unsafe { native_get(m as *mut std::ffi::c_void, name.as_ptr()) };
    if f.is_null() {
        die(0, "The C part of this program is missing something.".into(), "make the program again.");
    }
    f
}
