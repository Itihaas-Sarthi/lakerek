// ---- Python bridge (only added when a program uses import) ----
const PY_HOME: &str = "__LAKEREK_PY_HOME__";
type PO = *mut std::ffi::c_void;

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(name: *const u16, file: *mut std::ffi::c_void, flags: u32) -> *mut std::ffi::c_void;
    fn GetProcAddress(m: *mut std::ffi::c_void, name: *const std::ffi::c_char) -> *mut std::ffi::c_void;
}
#[cfg(unix)]
#[cfg_attr(target_os = "linux", link(name = "dl"))]
extern "C" {
    fn dlopen(name: *const std::ffi::c_char, flags: i32) -> *mut std::ffi::c_void;
    fn dlsym(m: *mut std::ffi::c_void, name: *const std::ffi::c_char) -> *mut std::ffi::c_void;
}

// Windows: PY_HOME is Python's folder (python3.dll lives there)
#[cfg(windows)]
unsafe fn py_open(line: usize) -> *mut std::ffi::c_void {
    let found = |d: &str| std::path::Path::new(d).join("python3.dll").exists();
    let mut home = PY_HOME.to_string();
    if !found(&home) {
        if let Ok(p) = std::env::var("PATH") {
            if let Some(d) = p.split(';').find(|d| !d.is_empty() && found(d)) {
                home = d.to_string();
            }
        }
    }
    let dll = std::path::Path::new(&home).join("python3.dll");
    let w: Vec<u16> = dll.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    let m = LoadLibraryExW(w.as_ptr(), std::ptr::null_mut(), 8);
    if !m.is_null() {
        }
    m
}
// Mac + Linux: PY_HOME is the path of Python's shared library (libpython3)
#[cfg(unix)]
unsafe fn py_open(_line: usize) -> *mut std::ffi::c_void {
    let flags = if cfg!(target_os = "macos") { 0x2 | 0x8 } else { 0x2 | 0x100 }; // load now, share symbols
    let c = std::ffi::CString::new(PY_HOME).unwrap();
    dlopen(c.as_ptr(), flags)
}
#[cfg(windows)]
unsafe fn py_sym(m: *mut std::ffi::c_void, n: &std::ffi::CStr) -> *mut std::ffi::c_void {
    GetProcAddress(m, n.as_ptr())
}
#[cfg(unix)]
unsafe fn py_sym(m: *mut std::ffi::c_void, n: &std::ffi::CStr) -> *mut std::ffi::c_void {
    dlsym(m, n.as_ptr())
}

struct PyApi {
    init: unsafe extern "C" fn(),
    inc: unsafe extern "C" fn(PO),
    dec: unsafe extern "C" fn(PO),
    import: unsafe extern "C" fn(*const std::ffi::c_char) -> PO,
    getattr: unsafe extern "C" fn(PO, *const std::ffi::c_char) -> PO,
    call: unsafe extern "C" fn(PO, PO) -> PO,
    tuple_new: unsafe extern "C" fn(isize) -> PO,
    tuple_set: unsafe extern "C" fn(PO, isize, PO) -> i32,
    long_ll: unsafe extern "C" fn(i64) -> PO,
    float_d: unsafe extern "C" fn(f64) -> PO,
    float_as: unsafe extern "C" fn(PO) -> f64,
    uni_from: unsafe extern "C" fn(*const u8, isize) -> PO,
    uni_as: unsafe extern "C" fn(PO, *mut isize) -> *const u8,
    str_: unsafe extern "C" fn(PO) -> PO,
    bool_from: unsafe extern "C" fn(i32) -> PO,
    is_true: unsafe extern "C" fn(PO) -> i32,
    add: unsafe extern "C" fn(PO, PO) -> PO,
    sub: unsafe extern "C" fn(PO, PO) -> PO,
    mul: unsafe extern "C" fn(PO, PO) -> PO,
    div: unsafe extern "C" fn(PO, PO) -> PO,
    rem: unsafe extern "C" fn(PO, PO) -> PO,
    neg: unsafe extern "C" fn(PO) -> PO,
    cmp: unsafe extern "C" fn(PO, PO, i32) -> PO,
    err_occ: unsafe extern "C" fn() -> PO,
    err_fetch: unsafe extern "C" fn(*mut PO, *mut PO, *mut PO),
    err_norm: unsafe extern "C" fn(*mut PO, *mut PO, *mut PO),
    list_new: unsafe extern "C" fn(isize) -> PO,
    list_set: unsafe extern "C" fn(PO, isize, PO) -> i32,
}

static PYAPI: std::sync::OnceLock<PyApi> = std::sync::OnceLock::new();

fn api(line: usize) -> &'static PyApi {
    PYAPI.get_or_init(|| unsafe { py_load(line) })
}

unsafe fn py_load(line: usize) -> PyApi {
    let m = py_open(line);
    if m.is_null() {
        die(line, "Python isn't installed on this computer, and `import` needs it.".to_string(),
            "install Python from python.org (tick 'Add python.exe to PATH'), then run this again.");
    }
    let sym = |n: &str| -> *mut std::ffi::c_void {
        let c = std::ffi::CString::new(n).unwrap();
        let p = py_sym(m, &c);
        if p.is_null() {
            die(line, format!("This Python is missing `{}`.", n), "install a newer Python (3.10 or later) from python.org.");
        }
        p
    };
    let a = PyApi {
        init: std::mem::transmute(sym("Py_Initialize")),
        inc: std::mem::transmute(sym("Py_IncRef")),
        dec: std::mem::transmute(sym("Py_DecRef")),
        import: std::mem::transmute(sym("PyImport_ImportModule")),
        getattr: std::mem::transmute(sym("PyObject_GetAttrString")),
        call: std::mem::transmute(sym("PyObject_CallObject")),
        tuple_new: std::mem::transmute(sym("PyTuple_New")),
        tuple_set: std::mem::transmute(sym("PyTuple_SetItem")),
        long_ll: std::mem::transmute(sym("PyLong_FromLongLong")),
        float_d: std::mem::transmute(sym("PyFloat_FromDouble")),
        float_as: std::mem::transmute(sym("PyFloat_AsDouble")),
        uni_from: std::mem::transmute(sym("PyUnicode_FromStringAndSize")),
        uni_as: std::mem::transmute(sym("PyUnicode_AsUTF8AndSize")),
        str_: std::mem::transmute(sym("PyObject_Str")),
        bool_from: std::mem::transmute(sym("PyBool_FromLong")),
        is_true: std::mem::transmute(sym("PyObject_IsTrue")),
        add: std::mem::transmute(sym("PyNumber_Add")),
        sub: std::mem::transmute(sym("PyNumber_Subtract")),
        mul: std::mem::transmute(sym("PyNumber_Multiply")),
        div: std::mem::transmute(sym("PyNumber_TrueDivide")),
        rem: std::mem::transmute(sym("PyNumber_Remainder")),
        neg: std::mem::transmute(sym("PyNumber_Negative")),
        cmp: std::mem::transmute(sym("PyObject_RichCompare")),
        err_occ: std::mem::transmute(sym("PyErr_Occurred")),
        err_fetch: std::mem::transmute(sym("PyErr_Fetch")),
        err_norm: std::mem::transmute(sym("PyErr_NormalizeException")),
        list_new: std::mem::transmute(sym("PyList_New")),
        list_set: std::mem::transmute(sym("PyList_SetItem")),
    };
    (a.init)();
    a
}

struct Py(PO);
impl Drop for Py {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { (api(0).dec)(self.0) }
        }
    }
}
impl Clone for Py {
    fn clone(&self) -> Py {
        if !self.0.is_null() {
            unsafe { (api(0).inc)(self.0) }
        }
        Py(self.0)
    }
}

fn py_fail(line: usize) -> ! {
    let a = api(line);
    let (mut t, mut v, mut tb): (PO, PO, PO) = (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
    unsafe {
        (a.err_fetch)(&mut t, &mut v, &mut tb);
        if t.is_null() {
            die(line, "Python had a problem.".to_string(), "");
        }
        (a.err_norm)(&mut t, &mut v, &mut tb);
    }
    let (tt, vv, _tbb) = (Py(t), Py(v), Py(tb));
    let name = py_s(&Py(unsafe { (a.getattr)(tt.0, c"__name__".as_ptr()) }));
    let msg = py_s(&vv);
    let fix = match name.as_str() {
        "ModuleNotFoundError" => {
            let m = msg.split('\'').nth(1).unwrap_or("it");
            format!("this library isn't installed yet. Open a terminal and run:  pip install {}", m.split('.').next().unwrap_or(m))
        }
        "AttributeError" => "check the spelling of the word after the dot. Capital letters matter in Python names.".to_string(),
        "TypeError" => "check the inputs you gave it: how many there are, and what kind they are.".to_string(),
        "ValueError" => "one of the inputs is the right kind of thing, but a value it can't use.".to_string(),
        "ZeroDivisionError" => "make sure you never divide by 0.".to_string(),
        _ => String::new(),
    };
    die(line, format!("Python said: {}: {}", name, msg), &fix)
}

fn ck(p: PO, line: usize) -> Py {
    if p.is_null() {
        py_fail(line)
    }
    Py(p)
}
fn py_import(name: &str, line: usize) -> Py {
    let a = api(line);
    let c = std::ffi::CString::new(name).unwrap();
    ck(unsafe { (a.import)(c.as_ptr()) }, line)
}
fn py_none() -> Py {
    py_get(&py_import("builtins", 0), "None", 0)
}
fn nn(o: Py) -> Py {
    if o.0.is_null() { py_none() } else { o }
}
fn py_get(o: &Py, name: &str, line: usize) -> Py {
    let c = std::ffi::CString::new(name).unwrap();
    let o = nn(o.clone());
    ck(unsafe { (api(line).getattr)(o.0, c.as_ptr()) }, line)
}
fn py_call(f: &Py, args: Vec<Py>, line: usize) -> Py {
    flush_out();
    let a = api(line);
    unsafe {
        let t = (a.tuple_new)(args.len() as isize);
        for (i, x) in args.into_iter().enumerate() {
            let x = nn(x);
            let p = x.0;
            std::mem::forget(x);
            (a.tuple_set)(t, i as isize, p);
        }
        let r = (a.call)(f.0, t);
        (a.dec)(t);
        ck(r, line)
    }
}
fn py_num(x: f64) -> Py {
    let a = api(0);
    unsafe { Py(if x.fract() == 0.0 && x.abs() < 9e15 { (a.long_ll)(x as i64) } else { (a.float_d)(x) }) }
}
fn py_txt(s: &str) -> Py {
    unsafe { Py((api(0).uni_from)(s.as_ptr(), s.len() as isize)) }
}
fn py_bool(b: bool) -> Py {
    unsafe { Py((api(0).bool_from)(b as i32)) }
}
fn py_f(o: &Py, line: usize) -> f64 {
    let a = api(line);
    let o = nn(o.clone());
    unsafe {
        let v = (a.float_as)(o.0);
        if v == -1.0 && !(a.err_occ)().is_null() {
            py_fail(line)
        }
        v
    }
}
fn py_s(o: &Py) -> String {
    if o.0.is_null() {
        return "nothing".to_string();
    }
    let a = api(0);
    unsafe {
        let s = (a.str_)(o.0);
        if s.is_null() {
            return "?".to_string();
        }
        let mut n: isize = 0;
        let p = (a.uni_as)(s, &mut n);
        let out = if p.is_null() { String::new() } else { String::from_utf8_lossy(std::slice::from_raw_parts(p, n as usize)).into_owned() };
        (a.dec)(s);
        out
    }
}
fn py_truth(o: &Py, line: usize) -> bool {
    if o.0.is_null() {
        return false;
    }
    let r = unsafe { (api(line).is_true)(o.0) };
    if r < 0 {
        py_fail(line)
    }
    r == 1
}
fn py_op(op: &str, x: Py, y: Py, line: usize) -> Py {
    let a = api(line);
    let (x, y) = (nn(x), nn(y));
    let f = match op { "+" => a.add, "-" => a.sub, "*" => a.mul, "/" => a.div, _ => a.rem };
    ck(unsafe { f(x.0, y.0) }, line)
}
fn py_neg(x: Py, line: usize) -> Py {
    let x = nn(x);
    ck(unsafe { (api(line).neg)(x.0) }, line)
}
fn py_cmp(op: i32, x: Py, y: Py, line: usize) -> bool {
    let (x, y) = (nn(x), nn(y));
    let r = ck(unsafe { (api(line).cmp)(x.0, y.0, op) }, line);
    py_truth(&r, line)
}
fn py_finish() {
    if PYAPI.get().is_some() {
        let sys = py_import("sys", 0);
        for n in ["stdout", "stderr"] {
            let s = py_get(&sys, n, 0);
            let f = py_get(&s, "flush", 0);
            py_call(&f, vec![], 0);
        }
    }
}

trait ToPy {
    fn to_py(&self) -> Py;
}
impl ToPy for f64 {
    fn to_py(&self) -> Py { py_num(*self) }
}
impl ToPy for String {
    fn to_py(&self) -> Py { py_txt(self) }
}
impl ToPy for bool {
    fn to_py(&self) -> Py { py_bool(*self) }
}
fn py_lst<T: ToPy>(l: &Lst<T>) -> Py {
    let a = api(0);
    let v = l.borrow();
    unsafe {
        let p = (a.list_new)(v.len() as isize);
        for (i, x) in v.iter().enumerate() {
            let o = x.to_py();
            let r = o.0;
            std::mem::forget(o);
            (a.list_set)(p, i as isize, r);
        }
        Py(p)
    }
}

fn py_dict<T: ToPy + Clone>(d: &Dct<T>) -> Py {
    let b = py_import("builtins", 0);
    let ks = newlst(d.borrow().0.iter().map(|p| p.0.to_string()).collect::<Vec<String>>());
    let vs = newlst(d.borrow().0.iter().map(|p| p.1.clone()).collect::<Vec<T>>());
    let z = py_call(&py_get(&b, "zip", 0), vec![py_lst(&ks), py_lst(&vs)], 0);
    py_call(&py_get(&b, "dict", 0), vec![z], 0)
}
