// The program that  lakerek run  starts stops when Lakerek itself is stopped. Otherwise it would go on by itself, with nobody to see it.
// Ctrl+C reaches both of them: then Lakerek waits, so a server can first help the visitors it has.
use std::process::{Command, ExitStatus};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

static CHILD: AtomicUsize = AtomicUsize::new(0);

#[cfg(windows)]
pub fn run(go: &mut Command) -> std::io::Result<ExitStatus> {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;
    #[repr(C)]
    #[derive(Default)]
    struct Limits { time: [i64; 2], flags: u32, size: [usize; 2], many: u32, cores: usize, class: [u32; 2], io: [u64; 6], memory: [usize; 4] }
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateJobObjectW(a: *const c_void, name: *const u16) -> *mut c_void;
        fn SetInformationJobObject(job: *mut c_void, what: i32, info: *const c_void, size: u32) -> i32;
        fn AssignProcessToJobObject(job: *mut c_void, process: *mut c_void) -> i32;
        fn SetConsoleCtrlHandler(f: extern "system" fn(u32) -> i32, add: i32) -> i32;
        fn WaitForSingleObject(h: *mut c_void, ms: u32) -> u32;
    }
    extern "system" fn told(kind: u32) -> i32 {
        if kind < 2 { return 1; } // Ctrl+C: the program hears it too, and Lakerek ends after it
        let h = CHILD.load(SeqCst);
        if h != 0 { unsafe { WaitForSingleObject(h as *mut c_void, 15000); } } // the window closes when this returns
        0
    }
    unsafe { SetConsoleCtrlHandler(told, 1); }
    let mut p = go.spawn()?;
    let h = p.as_raw_handle() as *mut c_void;
    CHILD.store(h as usize, SeqCst);
    // Windows stops everything in a job when the last one that holds it is gone, also when Lakerek is stopped the hard way.
    // What the program itself opens, like a browser, isn't in the job and stays
    const STOP_WITH_ME: u32 = 0x2000;
    const NOT_ITS_OWN: u32 = 0x1000;
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        let how = Limits { flags: STOP_WITH_ME | NOT_ITS_OWN, ..Default::default() };
        if !job.is_null() && SetInformationJobObject(job, 9, &how as *const _ as *const c_void, std::mem::size_of::<Limits>() as u32) != 0 { AssignProcessToJobObject(job, h); }
    }
    let end = p.wait();
    CHILD.store(0, SeqCst);
    end
}

#[cfg(unix)]
pub fn run(go: &mut Command) -> std::io::Result<ExitStatus> {
    extern "C" {
        fn signal(n: i32, f: usize) -> usize;
        fn kill(who: i32, n: i32) -> i32;
        fn getpgrp() -> i32;
        fn tcgetpgrp(f: i32) -> i32;
    }
    extern "C" fn told(n: i32) {
        let who = CHILD.load(SeqCst) as i32;
        // Ctrl+C in a terminal: the program hears it too, and twice would stop it at once
        if who > 0 && !(n == 2 && unsafe { (0..3).any(|f| tcgetpgrp(f) == getpgrp()) }) { unsafe { kill(who, n); } }
    }
    // Linux tells the program when Lakerek is gone, whatever happened to it
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        extern "C" { fn prctl(what: i32, a: u64, b: u64, c: u64, d: u64) -> i32; }
        unsafe { go.pre_exec(|| { prctl(1, 15, 0, 0, 0); Ok(()) }); }
    }
    let mut p = go.spawn()?;
    CHILD.store(p.id() as usize, SeqCst);
    for n in [1, 2, 15] { unsafe { signal(n, told as usize); } }
    let end = p.wait();
    CHILD.store(0, SeqCst);
    for n in [1, 2, 15] { unsafe { signal(n, 0); } }
    end
}
#[cfg(not(any(windows, unix)))]
pub fn run(go: &mut Command) -> std::io::Result<ExitStatus> { let _ = &CHILD; let _ = CHILD.load(SeqCst); go.status() }
