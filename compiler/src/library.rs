// lakerek library prices.lak
// Turns a Lakerek file into code that other languages use: C, C++, C#, Rust, Go, Java and Python call the .dll,
// JavaScript and TypeScript import the .mjs. Every function that says what it takes can be called.
use crate::*;

#[derive(Clone)]
pub struct Shared {
    pub name: String,
    pub line: usize,
    pub inputs: Vec<(String, Ty, String)>, // its name, kind, and that kind in Rust
    pub gives: Ty,
}
#[derive(Default, Clone)]
pub struct Found {
    pub shared: Vec<Shared>,
    pub left: Vec<(String, usize)>, // functions that don't say what they take
    pub things: Vec<(String, Vec<(String, Ty)>)>,
    pub spec: String, // the things, for the JavaScript side
}
thread_local! {
    pub static FOUND: std::cell::RefCell<Found> = Default::default();
}
pub static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn on() -> bool {
    ON.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn collect(c: &C, defs: &[Func], last: usize) {
    if !on() {
        return;
    }
    let mut f = Found::default();
    let mut once = HashSet::new();
    // a function for any kind of value has a copy for each kind. It's one function for everybody else
    for d in defs.iter().filter(|d| once.insert((d.line, no_marks(&d.name)))).filter(|d| d.line <= last && !d.name.starts_with("given_here") && !d.name.contains('.') && !d.name.starts_with("lak_test_")) {
        let tys = &c.fp[&d.name][..d.params.len()];
        if tys.iter().any(|t| t.is_none()) || !d.params.is_empty() && !c.said.contains(&d.name) && !c.said.contains(&no_marks(&d.name)) {
            f.left.push((d.name.clone(), d.line));
            continue;
        }
        let inputs = d.params.iter().zip(tys).map(|(n, t)| (plain(n).to_string(), t.unwrap(), rty(t.unwrap()))).collect();
        f.shared.push(Shared { name: d.name.clone(), line: d.line, inputs, gives: c.fr[&d.name].unwrap_or(Ty::Unit) });
    }
    f.things = c.things.iter().zip(&c.tf).map(|(t, k)| (t.0.clone(), t.1.iter().cloned().zip(k.iter().map(|k| k.unwrap_or(Ty::Text))).collect())).collect();
    f.spec = cloud::things(c);
    FOUND.with(|x| *x.borrow_mut() = f);
}

fn simple(t: Ty) -> bool {
    matches!(t, Ty::Num | Ty::Text | Ty::Bool | Ty::Unit)
}
fn note(src: &[&str], line: usize) -> String {
    let mut out = Vec::new();
    let mut k = line.saturating_sub(1);
    while k > 0 && src.get(k - 1).map_or(false, |l| l.trim_start().starts_with('#')) {
        out.push(src[k - 1].trim_start().trim_start_matches('#').trim().replace("*/", "* /"));
        k -= 1;
    }
    out.reverse();
    out.join(" ")
}

pub fn rust(code: &str, lib: &str, found: &Found) -> Result<String, String> {
    let line = code.lines().find_map(|l| l.trim_start().strip_prefix("let mut g = G {")).and_then(|l| l.trim_end().strip_suffix("};")).ok_or("I couldn't turn this program into a library.")?;
    // a part with a ready-made value can be left out, the others can't
    let code = &code.replacen("J::Obj(v) if TAKE_SOFT.with(|s| s.get()) && !v.iter()", "J::Obj(v) if !v.iter()", 1);
    let mut o = code.replacen("fn main()", "#[allow(dead_code)]\nfn main()", 1);
    o.push_str(&format!(
        r#"
// ---- the way in from other languages ----
struct Held(G);
unsafe impl Send for Held {{}} // only ever touched by whoever holds the lock
static LIBRARY: std::sync::Mutex<Option<Held>> = std::sync::Mutex::new(None);
thread_local! {{
    // the last 16 texts stay alive, so  printf("%s %s", a(), b())  works
    static LAST_TEXT: RefCell<std::collections::VecDeque<std::ffi::CString>> = RefCell::new(std::collections::VecDeque::new());
    static LAST_PROBLEM: RefCell<std::ffi::CString> = RefCell::new(std::ffi::CString::default());
}}
fn c_text(s: String) -> std::ffi::CString {{ std::ffi::CString::new(s.replace('\0', "")).unwrap_or_default() }}
fn give_text(s: String) -> *const std::ffi::c_char {{
    let s = c_text(s);
    let p = s.as_ptr(); // the letters don't move when the text does
    LAST_TEXT.with(|t| {{ let mut t = t.borrow_mut(); t.push_back(s); if t.len() > 16 {{ t.pop_front(); }} }});
    p
}}
unsafe fn read_text(p: *const std::ffi::c_char) -> String {{ if p.is_null() {{ String::new() }} else {{ std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned() }} }}
fn read_json<T: Take>(s: String, name: &str) -> T {{
    match jparse(&s) {{
        Some(j) => take_in(&j).unwrap_or_else(|e| die(0, format!("`{{}}` {{}}.", name, e), "")),
        None => die(0, format!("`{{}}` isn't JSON.", name), ""),
    }}
}}
// one caller at a time. A problem is kept for  {lib}_problem()  and never closes the program that called
fn library<R>(other: R, f: impl FnOnce(&mut G) -> R) -> R {{
    let mut held = LIBRARY.lock().unwrap_or_else(|e| e.into_inner());
    stack_room(512 << 10);
    TRY_DEPTH.with(|d| d.set(1));
    PROBLEM.with(|p| p.borrow_mut().clear());
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {{
        if held.is_none() {{
            let mut g = G {{{line}}};
            g_here(&mut g);
            run(&mut g);
            *held = Some(Held(g));
        }}
        g_here(&mut held.as_mut().unwrap().0);
        f(&mut held.as_mut().unwrap().0)
    }}));
    TRY_DEPTH.with(|d| d.set(0));
    calls_here().none();
    flush_out();
    let said = match r {{ Ok(_) => String::new(), Err(_) => PROBLEM.with(|p| {{ let p = p.borrow().clone(); if p.is_empty() {{ "Something went wrong inside the library.".into() }} else {{ p }} }}) }};
    LAST_PROBLEM.with(|p| *p.borrow_mut() = c_text(said));
    r.unwrap_or(other)
}}
#[no_mangle]
pub extern "C" fn {lib}_problem() -> *const std::ffi::c_char {{ give_text(LAST_PROBLEM.with(|p| p.borrow().to_string_lossy().into_owned())) }}
"#
    ));
    for s in &found.shared {
        let mut ins = Vec::new();
        let mut get = String::new();
        for (i, (n, t, rs)) in s.inputs.iter().enumerate() {
            match t {
                Ty::Num => ins.push(format!("a{}: f64", i)),
                Ty::Bool => {
                    ins.push(format!("a{}: i32", i));
                    get.push_str(&format!("    let a{i} = a{i} != 0;\n"));
                }
                Ty::Text => {
                    ins.push(format!("a{}: *const std::ffi::c_char", i));
                    get.push_str(&format!("    let a{i} = unsafe {{ read_text(a{i}) }};\n"));
                }
                Ty::List(E::Num) => {
                    ins.push(format!("a{i}: *const f64, a{i}_count: i32"));
                    get.push_str(&format!("    let a{i}: Vec<f64> = if a{i}.is_null() || a{i}_count < 1 {{ Vec::new() }} else {{ unsafe {{ std::slice::from_raw_parts(a{i}, a{i}_count as usize) }}.to_vec() }};\n"));
                }
                _ => {
                    ins.push(format!("a{}: *const std::ffi::c_char", i));
                    get.push_str(&format!("    let a{i} = unsafe {{ read_text(a{i}) }};\n"));
                }
            }
            let _ = (n, rs);
        }
        let args: Vec<String> = s.inputs.iter().enumerate().map(|(i, (n, t, rs))| match t {
            Ty::List(E::Num) => format!("newlst(a{})", i),
            t if simple(*t) => format!("a{}", i),
            _ => format!("read_json::<{}>(a{}, {:?})", rs, i, n),
        }).collect();
        let f = format!("f_{}(g{})", rid(&s.name), (0..args.len()).map(|i| format!(", b{}", i)).collect::<String>());
        let lets: String = args.iter().enumerate().map(|(i, a)| format!("let b{} = {}; ", i, a)).collect();
        let (out, body) = match s.gives {
            Ty::Num => (" -> f64", format!("library(f64::NAN, move |g| {{ {}{} }})", lets, f)),
            Ty::Bool => (" -> i32", format!("library(0, move |g| {{ {}{} as i32 }})", lets, f)),
            Ty::Unit => ("", format!("library((), move |g| {{ {}{}; }})", lets, f)),
            Ty::Text => (" -> *const std::ffi::c_char", format!("give_text(library(String::new(), move |g| {{ {}{} }}))", lets, f)),
            _ => (" -> *const std::ffi::c_char", format!("give_text(library(String::from(\"null\"), move |g| {{ {}{}.js() }}))", lets, f)),
        };
        o.push_str(&format!("#[no_mangle]\npub extern \"C\" fn {}_{}({}){} {{\n{}    {}\n}}\n", lib, rid(&no_marks(&s.name)), ins.join(", "), out, get, body));
    }
    Ok(o)
}

pub fn header(lib: &str, found: &Found, src: &[&str]) -> String {
    let up = lib.to_uppercase();
    let mut o = format!("// {lib}: made by Lakerek. Link with the {lib} library next to this file.\n// Text and JSON that come back stay good for the next few calls on the same thread, so copy what you keep.\n// After a call, {lib}_problem() is \"\" when it went well, or says what went wrong.\n// It's safe to call from many threads: they take turns.\n#ifndef {up}_H\n#define {up}_H\n#ifdef __cplusplus\nextern \"C\" {{\n#endif\n\nconst char *{lib}_problem(void);\n");
    for s in &found.shared {
        let mut notes = vec![note(src, s.line)];
        let mut ins = Vec::new();
        for (n, t, _) in &s.inputs {
            let n = c_name(n);
            ins.push(match t {
                Ty::Num => format!("double {}", n),
                Ty::Bool => format!("int {}", n),
                Ty::Text => format!("const char *{}", n),
                Ty::List(E::Num) => format!("const double *{n}, int {n}_count"),
                _ => {
                    notes.push(format!("{} is JSON: {}", n, json_like(*t, found)));
                    format!("const char *{}_json", n)
                }
            });
        }
        if !simple(s.gives) {
            notes.push(format!("gives JSON: {}", json_like(s.gives, found)));
        }
        let out = match s.gives { Ty::Num => "double ", Ty::Bool => "int ", Ty::Unit => "void ", _ => "const char *" };
        notes.retain(|n| !n.is_empty());
        o.push('\n');
        if !notes.is_empty() {
            o.push_str(&format!("// {}\n", notes.join(". ")));
        }
        o.push_str(&format!("{}{}_{}({});\n", out, lib, rid(&no_marks(&s.name)), if ins.is_empty() { "void".to_string() } else { ins.join(", ") }));
    }
    o + "\n#ifdef __cplusplus\n}\n#endif\n#endif\n"
}
fn c_name(n: &str) -> String {
    let n = &no_marks(n);
    let words = ["int", "double", "float", "char", "long", "short", "class", "new", "delete", "default", "case", "switch", "for", "while", "do", "return", "void", "struct", "union", "enum", "static", "const", "public", "private", "import", "package", "from", "with", "def", "pass", "lambda", "in", "is", "not", "and", "or", "if", "else", "try", "this", "var", "let", "function", "yield", "await", "async", "global", "del", "auto", "register", "signed", "unsigned", "volatile", "goto", "break", "continue", "template", "typename", "namespace", "using", "operator", "virtual", "friend", "inline", "export", "extends", "super", "typeof", "None", "True", "False", "as", "assert", "except", "finally", "raise", "nonlocal", "final", "byte", "boolean", "interface", "instanceof", "throw", "throws", "native", "abstract", "synchronized", "transient"];
    let r = rid(n);
    if words.contains(&r.as_str()) { format!("{}_", r) } else { r }
}
// {"name": text, "price": number}
fn json_like(t: Ty, f: &Found) -> String {
    fn go(t: Ty, f: &Found, d: usize) -> String {
        match t {
            Ty::Num => "number".into(),
            Ty::Bool => "true or false".into(),
            Ty::List(e) => format!("[{}, ...]", go(elem(e), f, d + 1)),
            Ty::Dict(e) => format!("{{\"key\": {}, ...}}", go(elem(e), f, d + 1)),
            Ty::Thing(i) if d < 4 => format!("{{{}}}", f.things[i as usize].1.iter().map(|(p, t)| format!("\"{}\": {}", plain(p), go(*t, f, d + 1))).collect::<Vec<_>>().join(", ")),
            Ty::Thing(_) => "{...}".into(),
            _ => "text".into(),
        }
    }
    go(t, f, 0)
}
fn ts(t: Ty, f: &Found) -> String {
    match t {
        Ty::Num => "number".into(),
        Ty::Bool => "boolean".into(),
        Ty::Unit => "void".into(),
        Ty::List(e) => match ts(elem(e), f) { x if x.contains(' ') => format!("({})[]", x), x => format!("{}[]", x) },
        Ty::Dict(e) => format!("Record<string, {}>", ts(elem(e), f)),
        Ty::Thing(i) => match f.things[i as usize].0.as_str() {
            n if n.starts_with("row__") => format!("[{}]", f.things[i as usize].1.iter().map(|p| ts(p.1, f)).collect::<Vec<_>>().join(", ")),
            n if n.starts_with("rec__") => format!("{{ {} }}", f.things[i as usize].1.iter().map(|p| format!("{}: {}", p.0, ts(p.1, f))).collect::<Vec<_>>().join("; ")),
            n => rid(plain(n)),
        },
        _ => "string".into(),
    }
}
fn ready(s: &Shared, n: &str) -> Option<String> {
    match sugar::ready(&s.name, n)? {
        sugar::Ready::Num(n) => Some(format!("{}", n)),
        sugar::Ready::Text(t) => Some(format!("{:?}", t)),
        sugar::Ready::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}
fn is_async(js: &str, s: &Shared) -> bool {
    js.contains(&format!("async function f_{}(", rid(&s.name)))
}
pub fn module(js: &str, lib: &str, found: &Found, src: &[&str]) -> String {
    let mut o = format!("// {lib}: made by Lakerek. For browsers, Node and any JavaScript or TypeScript project:\n//   import {{ {} }} from \"./{lib}.mjs\"\n", found.shared.iter().map(|s| rid(&no_marks(&s.name))).take(3).collect::<Vec<_>>().join(", "));
    let core: String = cloud::core();
    let has = |n: &str| core.contains(n) || js.contains(n);
    if !js.contains("const $THINGS") && !core.contains("const $THINGS") {
        o.push_str(&found.spec);
    }
    for (n, code) in [("function say(", "function say(s) { console.log(s.replace(/\\x1b\\[\\d+m/g, \"\")); }\n"), ("function flushOut(", "function flushOut() { }\n"), ("function tick(", "async function tick() { $n = 2000; }\n"), ("function colour(", "function colour(code, s) { return s; }\n"), ("function ask(", "function ask(p, line) { die(line || 0, \"There's nobody to ask in a library.\", \"take the answer as an input instead\"); }\n")] {
        if !has(n) {
            o.push_str(code);
        }
    }
    o.push_str("const $strict = true;\n");
    o.push_str(&core.replace("\"use strict\";\n", ""));
    o.push('\n');
    o.push_str(&js.replacen("lakStart(run, PY_MODS);", "", 1));
    o.push_str("\n// ---- the way in from other code ----\nconst $give = v => v === null || typeof v !== \"object\" ? v : JSON.parse(tojson(v));\nconst $input = (kind, v, name) => { if (v === undefined) throw new LakErr(0, \"`\" + name + \"` is missing.\"); try { return $fit(kind, v); } catch (e) { throw new LakErr(0, \"`\" + name + \"` \" + e.message + \".\"); } };\nawait run();\n");
    for s in &found.shared {
        let sync = !is_async(js, s);
        let ins: Vec<String> = s.inputs.iter().map(|(n, ..)| { let c = c_name(n); match ready(s, n) { Some(v) => format!("{} = {}", c, v), None => c } }).collect();
        let args: Vec<String> = s.inputs.iter().map(|(n, t, _)| format!("$input({}, {}, {:?})", cloud::kind_of(*t), c_name(n), n)).collect();
        let said = note(src, s.line);
        o.push_str(&format!("{}export {}function {}({}) {{ $cs = []; return $give({}f_{}({})); }}\n", if said.is_empty() { String::new() } else { format!("/** {} */\n", said) }, if sync { "" } else { "async " }, c_name(&no_marks(&s.name)), ins.join(", "), if sync { "" } else { "await " }, rid(&s.name), args.join(", ")));
    }
    o
}
pub fn types(js: &str, found: &Found, src: &[&str]) -> String {
    let mut o = String::from("// made by Lakerek\n");
    for (i, (n, parts)) in found.things.iter().enumerate() {
        if n.starts_with("row__") || n.starts_with("rec__") || parts.is_empty() {
            continue;
        }
        let _ = i;
        if parts[0].0.starts_with("as_") {
            o.push_str(&format!("export type {} = {};\n", rid(plain(n)), parts.iter().map(|p| ts(p.1, found)).collect::<Vec<_>>().join(" | ")));
            continue;
        }
        o.push_str(&format!("export interface {} {{\n{}}}\n", rid(plain(n)), parts.iter().map(|(p, t)| format!("  {}: {}{};\n", plain(p), ts(*t, found), if matches!(t, Ty::Thing(_)) { " | null" } else { "" })).collect::<String>()));
    }
    for s in &found.shared {
        let said = note(src, s.line);
        let out = ts(s.gives, found);
        o.push_str(&format!("{}export function {}({}): {};\n", if said.is_empty() { String::new() } else { format!("/** {} */\n", said) }, c_name(&no_marks(&s.name)), s.inputs.iter().map(|(n, t, _)| format!("{}{}: {}", c_name(n), if ready(s, n).is_some() { "?" } else { "" }, ts(*t, found))).collect::<Vec<_>>().join(", "), if is_async(js, s) { format!("Promise<{}>", out) } else { out }));
    }
    o
}
pub fn python(lib: &str, found: &Found, src: &[&str]) -> String {
    let mut o = format!("# {lib}: made by Lakerek. Use it with:  import {lib}\nimport ctypes, json, os, sys\n\n_name = {{\"win32\": \"{lib}.dll\", \"darwin\": \"lib{lib}.dylib\"}}.get(sys.platform, \"lib{lib}.so\")\n_lib = ctypes.CDLL(os.path.join(os.path.dirname(os.path.abspath(__file__)), _name))\n_lib.{lib}_problem.restype = ctypes.c_char_p\n\n\nclass LakerekProblem(Exception):\n    pass\n\n\ndef _done(value):\n    said = _lib.{lib}_problem().decode()\n    if said:\n        raise LakerekProblem(said)\n    return value\n");
    for s in &found.shared {
        let f = format!("_lib.{}_{}", lib, rid(&no_marks(&s.name)));
        let (mut kinds, mut args) = (Vec::new(), Vec::new());
        for (n, t, _) in &s.inputs {
            let n = c_name(n);
            match t {
                Ty::Num => { kinds.push("ctypes.c_double".to_string()); args.push(n); }
                Ty::Bool => { kinds.push("ctypes.c_int".into()); args.push(format!("int(bool({}))", n)); }
                Ty::Text => { kinds.push("ctypes.c_char_p".into()); args.push(format!("str({}).encode()", n)); }
                Ty::List(E::Num) => { kinds.push("ctypes.POINTER(ctypes.c_double)".into()); kinds.push("ctypes.c_int".into()); args.push(format!("(ctypes.c_double * len({n}))(*{n})")); args.push(format!("len({})", n)); }
                _ => { kinds.push("ctypes.c_char_p".into()); args.push(format!("json.dumps({}).encode()", n)); }
            }
        }
        let py = |v: String| match v.as_str() { "true" => "True".into(), "false" => "False".into(), _ => v };
        let ins: Vec<String> = s.inputs.iter().map(|(n, ..)| { let c = c_name(n); match ready(s, n) { Some(v) => format!("{}={}", c, py(v)), None => c } }).collect();
        let said = note(src, s.line);
        let call = format!("{}({})", f, args.join(", "));
        let back = match s.gives { Ty::Num => call, Ty::Bool => format!("bool({})", call), Ty::Unit => call, Ty::Text => format!("{}.decode()", call), _ => format!("json.loads({}.decode())", call) };
        o.push_str(&format!("\n\n{f}.argtypes = [{}]\n{f}.restype = {}\n\n\ndef {}({}):\n{}    return _done({})\n", kinds.join(", "), match s.gives { Ty::Num => "ctypes.c_double", Ty::Bool => "ctypes.c_int", Ty::Unit => "None", _ => "ctypes.c_char_p" }, c_name(&no_marks(&s.name)), ins.join(", "), if said.is_empty() { String::new() } else { format!("    \"\"\"{}\"\"\"\n", said.replace('\\', "").replace('"', "'")) }, back));
    }
    o
}
// Java 22 and up can call a .dll without any extra code
pub fn java(lib: &str, found: &Found, src: &[&str]) -> String {
    let class: String = lib.split('_').map(|w| { let mut c = w.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) }).collect();
    let mut o = format!("// {lib}: made by Lakerek. Needs Java 22 or newer. Run java with  --enable-native-access=ALL-UNNAMED\n// The library file has to be in the folder the program starts from, or give its folder with  -Dlakerek.folder=...\nimport java.lang.foreign.*;\nimport java.lang.invoke.MethodHandle;\nimport java.nio.file.Path;\n\npublic final class {class} {{\n    public static final class Problem extends RuntimeException {{ Problem(String said) {{ super(said); }} }}\n\n    private static final SymbolLookup LIB = SymbolLookup.libraryLookup(Path.of(System.getProperty(\"lakerek.folder\", \".\"), System.mapLibraryName(\"{lib}\")).toAbsolutePath(), Arena.global());\n    private static final ValueLayout D = ValueLayout.JAVA_DOUBLE, I = ValueLayout.JAVA_INT, P = ValueLayout.ADDRESS;\n    private static MethodHandle find(String name, FunctionDescriptor kind) {{ return Linker.nativeLinker().downcallHandle(LIB.find(name).orElseThrow(), kind); }}\n    private static final MethodHandle PROBLEM = find(\"{lib}_problem\", FunctionDescriptor.of(P));\n    private static String text(Object p) {{ return ((MemorySegment) p).reinterpret(Long.MAX_VALUE).getString(0); }}\n    private static void check() throws Throwable {{ String said = text(PROBLEM.invoke()); if (!said.isEmpty()) throw new Problem(said); }}\n");
    for s in &found.shared {
        let (mut kinds, mut ins, mut args) = (Vec::new(), Vec::new(), Vec::new());
        let mut said = vec![note(src, s.line)];
        for (n, t, _) in &s.inputs {
            let n = c_name(n);
            match t {
                Ty::Num => { kinds.push("D"); ins.push(format!("double {}", n)); args.push(n); }
                Ty::Bool => { kinds.push("I"); ins.push(format!("boolean {}", n)); args.push(format!("{} ? 1 : 0", n)); }
                Ty::Text => { kinds.push("P"); ins.push(format!("String {}", n)); args.push(format!("a.allocateFrom({})", n)); }
                Ty::List(E::Num) => { kinds.push("P"); kinds.push("I"); ins.push(format!("double[] {}", n)); args.push(format!("a.allocateFrom(ValueLayout.JAVA_DOUBLE, {})", n)); args.push(format!("{}.length", n)); }
                _ => { said.push(format!("{}Json: {}", n, json_like(*t, found))); kinds.push("P"); ins.push(format!("String {}Json", n)); args.push(format!("a.allocateFrom({}Json)", n)); }
            }
        }
        if !simple(s.gives) {
            said.push(format!("gives JSON: {}", json_like(s.gives, found)));
        }
        said.retain(|x| !x.is_empty());
        let (kind, out, back) = match s.gives { Ty::Num => ("D", "double", "(double) r"), Ty::Bool => ("I", "boolean", "(int) r != 0"), Ty::Unit => ("", "void", ""), _ => ("P", "String", "text(r)") };
        let n = rid(&no_marks(&s.name));
        let up = n.to_uppercase();
        let desc = if kind.is_empty() { format!("FunctionDescriptor.ofVoid({})", kinds.join(", ")) } else { format!("FunctionDescriptor.of({})", std::iter::once(kind).chain(kinds).collect::<Vec<_>>().join(", ")) };
        let all = args.join(", ");
        let body = if kind.is_empty() { format!("F_{up}.invoke({all}); check();") } else { format!("Object r = F_{up}.invoke({all}); {out} v = {back}; check(); return v;") };
        o.push_str(&format!("\n    private static final MethodHandle F_{up} = find(\"{lib}_{n}\", {desc});\n{}    public static {out} {}({}) {{\n        try (Arena a = Arena.ofConfined()) {{ {body} }}\n        catch (RuntimeException e) {{ throw e; }}\n        catch (Throwable e) {{ throw new Problem(e.toString()); }}\n    }}\n", if said.is_empty() { String::new() } else { format!("    /** {} */\n", said.join(". ")) }, c_name(&no_marks(&s.name)), ins.join(", ")));
    }
    o + "}\n"
}

// add_tax -> AddTax
fn big_name(n: &str) -> String {
    let o: String = rid(&no_marks(n)).split('_').map(|w| { let mut c = w.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) }).collect();
    if o.is_empty() || o.starts_with(|c: char| c.is_ascii_digit()) { format!("The{}", o) } else { o }
}
// only the last inputs can be left out
fn can_leave(s: &Shared, i: usize) -> bool {
    s.inputs[i..].iter().all(|(n, ..)| ready(s, n).is_some())
}
fn own_things(found: &Found) -> Vec<&(String, Vec<(String, Ty)>)> {
    found.things.iter().filter(|(n, p)| !n.starts_with("row__") && !n.starts_with("rec__") && !p.is_empty() && !p[0].0.starts_with("as_")).collect()
}
fn no_xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
fn sharp(t: Ty, f: &Found) -> String {
    match t {
        Ty::Num => "double".into(),
        Ty::Bool => "bool".into(),
        Ty::Text => "string".into(),
        Ty::Unit => "void".into(),
        Ty::List(e) => format!("List<{}>", sharp(elem(e), f)),
        Ty::Dict(e) => format!("Dictionary<string, {}>", sharp(elem(e), f)),
        Ty::Thing(i) if own_things(f).iter().any(|t| t.0 == f.things[i as usize].0) => big_name(plain(&f.things[i as usize].0)),
        _ => "JsonElement".into(),
    }
}
// Works from C# 5 and .NET Framework 4.5 up to today's .NET, without any package
pub fn csharp(lib: &str, found: &Found, src: &[&str]) -> String {
    let words = ["abstract", "as", "base", "bool", "break", "byte", "case", "catch", "char", "checked", "class", "const", "continue", "decimal", "default", "delegate", "do", "double", "else", "enum", "event", "explicit", "extern", "false", "finally", "fixed", "float", "for", "foreach", "goto", "if", "implicit", "in", "int", "interface", "internal", "is", "lock", "long", "namespace", "new", "null", "object", "operator", "out", "override", "params", "private", "protected", "public", "readonly", "ref", "return", "sbyte", "sealed", "short", "sizeof", "stackalloc", "static", "string", "struct", "switch", "this", "throw", "true", "try", "typeof", "uint", "ulong", "unchecked", "unsafe", "ushort", "using", "virtual", "void", "volatile", "while"];
    let name = |n: &str| { let n = rid(&no_marks(n)); if words.contains(&n.as_str()) { format!("@{}", n) } else { n } };
    let class = sharp_class(lib, found);
    let mut o = format!("// {lib}: made by Lakerek. Add this file to your project, and put the {lib} library (.dll, .so or .dylib) next to your program.\n// Nothing to install. The program has to be a 64-bit one, like Lakerek's library.\n//   using {}Library;   ...   {class}.{}(...)\n// When something goes wrong you get a LakerekProblem that says what. It's safe to call from many threads: they take turns.\nusing System;\nusing System.Collections.Generic;\nusing System.Runtime.InteropServices;\nusing System.Text;\n#if NET5_0_OR_GREATER\nusing System.Text.Json;\nusing System.Text.Json.Serialization;\n#endif\n\nnamespace {}Library\n{{\n    public sealed class LakerekProblem : Exception {{ public LakerekProblem(string said) : base(said) {{ }} }}\n", big_name(lib), big_name(&found.shared[0].name), big_name(lib));
    let things = own_things(found);
    if !things.is_empty() {
        o.push_str("\n#if NET5_0_OR_GREATER\n");
        for (n, parts) in &things {
            o.push_str(&format!("    public sealed class {}\n    {{\n", big_name(plain(n))));
            for (p, t) in parts {
                let k = sharp(*t, found);
                let first = match t { Ty::Text => " = \"\";".to_string(), Ty::List(_) | Ty::Dict(_) => format!(" = new {}();", k), _ => String::new() };
                // C# doesn't let a part have the name of its class
                let mut part = big_name(plain(p));
                if part == big_name(plain(n)) { part.push_str("Value") }
                // properties with a first value need C# 6, so the ones here are plain parts
                o.push_str(&format!("        [JsonPropertyName(\"{}\"), JsonInclude] public {} {}{}\n", plain(p), k, part, if first.is_empty() { ";".into() } else { first }));
            }
            o.push_str("    }\n");
        }
        o.push_str("#endif\n");
    }
    o.push_str(&format!("\n    public static class {class}\n    {{\n        [DllImport(\"{lib}\", CallingConvention = CallingConvention.Cdecl)] private static extern IntPtr {lib}_problem();\n        // Lakerek's texts are UTF-8 with a 0 at the end\n        private static byte[] ToLakerek(string s) {{ return Encoding.UTF8.GetBytes((s ?? \"\") + \"\\0\"); }}\n        private static string FromLakerek(IntPtr p)\n        {{\n            if (p == IntPtr.Zero) return \"\";\n            int n = 0;\n            while (Marshal.ReadByte(p, n) != 0) n++;\n            byte[] b = new byte[n];\n            Marshal.Copy(p, b, 0, n);\n            return Encoding.UTF8.GetString(b);\n        }}\n        private static void Check() {{ string said = FromLakerek({lib}_problem()); if (said != \"\") throw new LakerekProblem(said); }}\n"));
    for s in &found.shared {
        let f = format!("{}_{}", lib, rid(&no_marks(&s.name)));
        let up = big_name(&s.name);
        let hard = !simple(s.gives) || s.inputs.iter().any(|i| !simple(i.1) && i.1 != Ty::List(E::Num));
        let (mut takes, mut ins, mut args, mut typed, mut pass) = (vec![], vec![], vec![], vec![], vec![]);
        let mut said = vec![note(src, s.line)];
        for (i, (n, t, _)) in s.inputs.iter().enumerate() {
            let n = name(n);
            let first = ready(s, &s.inputs[i].0).filter(|_| can_leave(s, i)).map_or(String::new(), |v| format!(" = {}", v));
            match t {
                Ty::Num => { takes.push(format!("double a{}", i)); ins.push(format!("double {}{}", n, first)); args.push(n.clone()); }
                Ty::Bool => { takes.push(format!("int a{}", i)); ins.push(format!("bool {}{}", n, first)); args.push(format!("{} ? 1 : 0", n)); }
                Ty::Text => { takes.push(format!("byte[] a{}", i)); ins.push(format!("string {}{}", n, first)); args.push(format!("ToLakerek({})", n)); }
                Ty::List(E::Num) => { takes.push(format!("double[] a{}, int a{}_count", i, i)); ins.push(format!("double[] {}", n)); args.push(format!("{}", n)); args.push(format!("{}.Length", n)); }
                _ => { said.push(format!("{}Json: {}", n, json_like(*t, found))); takes.push(format!("byte[] a{}", i)); ins.push(format!("string {}Json", n)); args.push(format!("ToLakerek({}Json)", n)); }
            }
            typed.push(if *t == Ty::List(E::Num) { format!("double[] {}", n) } else { format!("{} {}{}", sharp(*t, found), n, first) });
            pass.push(if simple(*t) || *t == Ty::List(E::Num) { n } else { format!("JsonSerializer.Serialize({})", n) });
        }
        if !simple(s.gives) { said.push(format!("gives JSON: {}", json_like(s.gives, found))) }
        said.retain(|x| !x.is_empty());
        let (raw, out, back) = match s.gives { Ty::Num => ("double", "double", "r"), Ty::Bool => ("int", "bool", "r != 0"), Ty::Unit => ("void", "void", ""), _ => ("IntPtr", "string", "FromLakerek(r)") };
        o.push_str(&format!("\n        [DllImport(\"{lib}\", CallingConvention = CallingConvention.Cdecl)] private static extern {} {}({});\n", raw, f, takes.join(", ")));
        if !said.is_empty() { o.push_str(&format!("        /// <summary>{}</summary>\n", no_xml(&said.join(". ")))) }
        let all = args.join(", ");
        let body = if raw == "void" { format!("{}({}); Check();", f, all) } else { format!("{} r = {}({}); {} v = {}; Check(); return v;", raw, f, all, out, back) };
        o.push_str(&format!("        public static {} {}{}({}) {{ {} }}\n", out, up, if hard { "Json" } else { "" }, ins.join(", "), body));
        if hard {
            let kind = sharp(s.gives, found);
            let call = format!("{}Json({})", up, pass.join(", "));
            let body = if simple(s.gives) { format!("{}{};", if s.gives == Ty::Unit { "" } else { "return " }, call) } else { format!("return JsonSerializer.Deserialize<{}>({});", kind, call) };
            let said = note(src, s.line);
            o.push_str(&format!("#if NET5_0_OR_GREATER\n{}        public static {} {}({}) {{ {} }}\n#endif\n", if said.is_empty() { String::new() } else { format!("        /// <summary>{}</summary>\n", no_xml(&said)) }, kind, up, typed.join(", "), body));
        }
    }
    o + "    }\n}\n"
}
fn sharp_class(lib: &str, found: &Found) -> String {
    let c = big_name(lib);
    if found.shared.iter().any(|s| big_name(&s.name) == c || format!("{}Json", big_name(&s.name)) == c) || own_things(found).iter().any(|t| big_name(plain(&t.0)) == c) { format!("{}Functions", c) } else { c }
}
// One file for a Rust project:  mod prices;   It finds the library while the program runs, so there's nothing to link
pub fn rust_side(lib: &str, found: &Found, src: &[&str]) -> String {
    let words = ["as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "static", "struct", "trait", "true", "type", "unsafe", "use", "where", "while", "async", "await", "dyn", "abstract", "become", "box", "do", "final", "macro", "override", "priv", "typeof", "unsized", "virtual", "yield", "try", "gen", "self", "super"];
    let name = |n: &str| { let n = rid(&no_marks(n)); if words.contains(&n.as_str()) { format!("{}_", n) } else { n } };
    let example = &found.shared[0];
    let mut o = format!(r#"// {lib}: made by Lakerek. Copy this file into your project's src folder:
//   mod {lib};
//   let answer = {lib}::{}(...)?;
// Put the {lib} library (.dll, .so or .dylib) next to your program, or say where it is with the {} setting (its whole path).
// Every function gives a Result: the answer, or a text that says what went wrong. It's safe to call from many threads: they take turns.
#![allow(dead_code)]
use std::ffi::{{c_char, c_void, CStr, CString}};
use std::sync::OnceLock;

fn text_in(s: &str) -> CString {{
    CString::new(s.replace('\0', "")).unwrap_or_default()
}}
unsafe fn text_out(p: *const c_char) -> String {{
    if p.is_null() {{ String::new() }} else {{ CStr::from_ptr(p).to_string_lossy().into_owned() }}
}}
// the library stays open until the program ends
fn library() -> Result<usize, String> {{
    static LIBRARY: OnceLock<Result<usize, String>> = OnceLock::new();
    LIBRARY.get_or_init(|| {{
        let file = if cfg!(windows) {{ "{lib}.dll" }} else if cfg!(target_os = "macos") {{ "lib{lib}.dylib" }} else {{ "lib{lib}.so" }};
        let path = match std::env::var_os("{}") {{
            Some(p) => std::path::PathBuf::from(p),
            None => std::env::current_exe().map_err(|e| e.to_string())?.with_file_name(file),
        }};
        if !path.is_file() {{
            return Err(format!("{{}} isn't there. Put it next to the program.", path.display()));
        }}
        open(&path).ok_or_else(|| format!("{{}} couldn't be opened. Is it made for this kind of computer?", path.display()))
    }}).clone()
}}
#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {{
    fn LoadLibraryW(path: *const u16) -> *mut c_void;
    fn GetProcAddress(library: *mut c_void, name: *const c_char) -> *mut c_void;
}}
#[cfg(windows)]
fn open(path: &std::path::Path) -> Option<usize> {{
    use std::os::windows::ffi::OsStrExt;
    let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    Some(unsafe {{ LoadLibraryW(path.as_ptr()) }} as usize).filter(|p| *p != 0)
}}
#[cfg(windows)]
unsafe fn place(library: usize, name: &CStr) -> *mut c_void {{
    GetProcAddress(library as *mut c_void, name.as_ptr())
}}
#[cfg(unix)]
#[cfg_attr(not(target_os = "macos"), link(name = "dl"))]
extern "C" {{
    fn dlopen(path: *const c_char, how: i32) -> *mut c_void;
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
}}
#[cfg(unix)]
fn open(path: &std::path::Path) -> Option<usize> {{
    use std::os::unix::ffi::OsStrExt;
    let path = CString::new(path.as_os_str().as_bytes()).ok()?;
    Some(unsafe {{ dlopen(path.as_ptr(), 2) }} as usize).filter(|p| *p != 0)
}}
#[cfg(unix)]
unsafe fn place(library: usize, name: &CStr) -> *mut c_void {{
    dlsym(library as *mut c_void, name.as_ptr())
}}
fn find(name: &str) -> Result<*mut c_void, String> {{
    let p = unsafe {{ place(library()?, &text_in(name)) }};
    if p.is_null() {{ Err(format!("The library has no `{{}}`. Make it again with  lakerek library", name)) }} else {{ Ok(p) }}
}}
fn done<T>(value: T) -> Result<T, String> {{
    let said = unsafe {{ let f: unsafe extern "C" fn() -> *const c_char = std::mem::transmute(find("{lib}_problem")?); text_out(f()) }};
    if said.is_empty() {{ Ok(value) }} else {{ Err(said) }}
}}
"#, name(&example.name), format!("{}_LIBRARY", lib.to_uppercase()), format!("{}_LIBRARY", lib.to_uppercase()));
    for s in &found.shared {
        let (mut takes, mut ins, mut args, mut lets) = (vec![], vec![], vec![], String::new());
        let mut said = vec![note(src, s.line)];
        for (n, t, _) in &s.inputs {
            let own = name(n);
            match t {
                Ty::Num => { takes.push("f64"); ins.push(format!("{}: f64", own)); args.push(own); }
                Ty::Bool => { takes.push("i32"); ins.push(format!("{}: bool", own)); args.push(format!("{} as i32", own)); }
                Ty::Text => { takes.push("*const c_char"); ins.push(format!("{}: &str", own)); lets.push_str(&format!("    let {own} = text_in({own});\n")); args.push(format!("{}.as_ptr()", own)); }
                Ty::List(E::Num) => { takes.push("*const f64, i32"); ins.push(format!("{}: &[f64]", own)); args.push(format!("{}.as_ptr(), {}.len() as i32", own, own)); }
                _ => { said.push(format!("`{}_json` is JSON: {}", own, json_like(*t, found))); takes.push("*const c_char"); ins.push(format!("{}_json: &str", own)); lets.push_str(&format!("    let {own}_json = text_in({own}_json);\n")); args.push(format!("{}_json.as_ptr()", own)); }
            }
        }
        if !simple(s.gives) { said.push(format!("Gives JSON: {}", json_like(s.gives, found))) }
        said.retain(|x| !x.is_empty());
        let (raw, out) = match s.gives { Ty::Num => (" -> f64", "f64"), Ty::Bool => (" -> i32", "bool"), Ty::Unit => ("", "()"), _ => (" -> *const c_char", "String") };
        let call = format!("f({})", args.join(", "));
        let call = match s.gives { Ty::Num | Ty::Unit => call, Ty::Bool => format!("{} != 0", call), _ => format!("text_out({})", call) };
        o.push_str(&format!("\n{}pub fn {}({}) -> Result<{}, String> {{\n    let f: unsafe extern \"C\" fn({}){} = unsafe {{ std::mem::transmute(find(\"{}_{}\")?) }};\n{}    done(unsafe {{ {} }})\n}}\n", if said.is_empty() { String::new() } else { format!("/// {}\n", said.join(". ")) }, name(&s.name), ins.join(", "), out, takes.join(", "), raw, lib, rid(&no_marks(&s.name)), lets, call));
    }
    o
}
// Go needs its cgo, which needs a C compiler
pub fn go_side(lib: &str, found: &Found, src: &[&str]) -> String {
    let words = ["break", "case", "chan", "const", "continue", "default", "defer", "else", "fallthrough", "for", "func", "go", "goto", "if", "import", "interface", "map", "package", "range", "return", "select", "struct", "switch", "type", "var", "string", "bool", "len", "error", "problem", "text", "C", "unsafe", "errors", "runtime", "nil", "f", "v"];
    let name = |n: &str| { let n = rid(&no_marks(n)); if words.contains(&n.as_str()) { format!("{}_", n) } else { n } };
    let texts = found.shared.iter().any(|s| s.inputs.iter().any(|i| !matches!(i.1, Ty::Num | Ty::Bool)));
    let mut o = format!("// Package {lib} is made by Lakerek. Copy this file, {lib}.h and the {lib} library into a folder called {lib} in your project.\n// It uses cgo, so it needs a C compiler. While the program runs, the library has to be next to it (Windows) or in that folder.\n// Every function gives an error when something goes wrong. It's safe to call from many goroutines: they take turns.\npackage {lib}\n\n/*\n#cgo LDFLAGS: -L${{SRCDIR}} -l{lib}\n#cgo linux darwin LDFLAGS: -Wl,-rpath,${{SRCDIR}}\n#include <stdlib.h>\n#include \"{lib}.h\"\n*/\nimport \"C\"\n\nimport (\n\t\"errors\"\n\t\"runtime\"\n{})\n\n// a problem belongs to the thread that made the call\nfunc problem() error {{\n\tif said := C.GoString(C.{lib}_problem()); said != \"\" {{\n\t\treturn errors.New(said)\n\t}}\n\treturn nil\n}}\n", if texts { "\t\"unsafe\"\n" } else { "" });
    for s in &found.shared {
        let (mut ins, mut args, mut lets) = (vec![], vec![], String::new());
        let mut said = vec![note(src, s.line)];
        for (i, (n, t, _)) in s.inputs.iter().enumerate() {
            let n = name(n);
            match t {
                Ty::Num => { ins.push(format!("{} float64", n)); args.push(format!("C.double({})", n)); }
                Ty::Bool => { ins.push(format!("{} bool", n)); lets.push_str(&format!("\ta{i} := C.int(0)\n\tif {n} {{\n\t\ta{i} = 1\n\t}}\n")); args.push(format!("a{}", i)); }
                Ty::List(E::Num) => { ins.push(format!("{} []float64", n)); lets.push_str(&format!("\tvar a{i} *C.double\n\tif len({n}) > 0 {{\n\t\ta{i} = (*C.double)(unsafe.Pointer(&{n}[0]))\n\t}}\n")); args.push(format!("a{}, C.int(len({}))", i, n)); }
                t => {
                    let n = if *t == Ty::Text { n } else { said.push(format!("{}Json is JSON: {}", n, json_like(*t, found))); format!("{}Json", n) };
                    ins.push(format!("{} string", n));
                    lets.push_str(&format!("\ta{i} := C.CString({n})\n\tdefer C.free(unsafe.Pointer(a{i}))\n"));
                    args.push(format!("a{}", i));
                }
            }
        }
        if !simple(s.gives) { said.push(format!("Gives JSON: {}", json_like(s.gives, found))) }
        said.retain(|x| !x.is_empty());
        let call = format!("C.{}_{}({})", lib, rid(&no_marks(&s.name)), args.join(", "));
        let (out, body) = match s.gives {
            Ty::Unit => ("error", format!("\t{}\n\treturn problem()\n", call)),
            Ty::Num => ("(float64, error)", format!("\tv := float64({})\n\treturn v, problem()\n", call)),
            Ty::Bool => ("(bool, error)", format!("\tv := {} != 0\n\treturn v, problem()\n", call)),
            _ => ("(string, error)", format!("\tv := C.GoString({})\n\treturn v, problem()\n", call)),
        };
        o.push_str(&format!("\n{}func {}({}) {} {{\n\truntime.LockOSThread()\n\tdefer runtime.UnlockOSThread()\n{}{}}}\n", if said.is_empty() { String::new() } else { format!("// {} {}\n", big_name(&s.name), said.join(". ")) }, big_name(&s.name), ins.join(", "), out, lets, body));
    }
    o
}

pub fn make(path: &Path, src: &str, code: &str, js: &str) -> Result<i32, String> {
    let found = FOUND.with(|f| f.borrow().clone());
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let mut lib: String = rid(&stem.replace([' ', '-', '.'], "_"));
    if lib.starts_with(|c: char| c.is_ascii_digit()) {
        lib = format!("lib_{}", lib);
    }
    if found.shared.is_empty() {
        println!("Nothing in {} can be used from another language yet.\nWhat to do: say what a function takes and gives, like:  function tax price as number gives number = price * 0.18", path.display());
        return Ok(1);
    }
    let lines: Vec<&str> = src.lines().collect();
    let dir = path.with_file_name(format!("{}_library", stem));
    std::fs::create_dir_all(&dir).map_err(|e| format!("Couldn't make {}: {}", dir.display(), e))?;
    let file = if cfg!(windows) { format!("{}.dll", lib) } else if cfg!(target_os = "macos") { format!("lib{}.dylib", lib) } else { format!("lib{}.so", lib) };
    let rs = std::env::temp_dir().join(format!("lakerek-{:016x}.rs", hash(code)));
    native_as(&rust(code, &lib, &found)?, &rs, &dir.join(&file), &["--crate-type", "cdylib"])?;
    let _ = std::fs::remove_file(&rs);
    let class: String = lib.split('_').map(|w| { let mut c = w.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) }).collect();
    let files = [(format!("{}.h", lib), header(&lib, &found, &lines)), (format!("{}.mjs", lib), module(js, &lib, &found, &lines)), (format!("{}.d.mts", lib), types(js, &found, &lines)), (format!("{}.py", lib), python(&lib, &found, &lines)), (format!("{}.java", class), java(&lib, &found, &lines)), (format!("{}.cs", class), csharp(&lib, &found, &lines)), (format!("{}.rs", lib), rust_side(&lib, &found, &lines)), (format!("{}.go", lib), go_side(&lib, &found, &lines))];
    for (n, t) in &files {
        std::fs::write(dir.join(n), t).map_err(|e| format!("Couldn't write {}: {}", n, e))?;
    }
    println!("Made {}, with {} function{}: {}", dir.display(), found.shared.len(), if found.shared.len() == 1 { "" } else { "s" }, found.shared.iter().map(|s| no_marks(&s.name)).collect::<Vec<_>>().join(", "));
    println!("  C and C++                  {} and {}", files[0].0, file);
    println!("  JavaScript and TypeScript  {} and {}", files[1].0, files[2].0);
    println!("  Python                     {} and {}", files[3].0, file);
    println!("  Java 22 or newer           {} and {}", files[4].0, file);
    println!("  C# and .NET                {} and {}", files[5].0, file);
    println!("  Rust                       {} and {}", files[6].0, file);
    println!("  Go                         {}, {} and {}", files[7].0, files[0].0, file);
    if !found.left.is_empty() {
        println!("Left out, because they don't say what they take: {}\nWhat to do: write the kinds, like:  function {} price as number =", found.left.iter().map(|f| no_marks(&f.0)).collect::<Vec<_>>().join(", "), no_marks(&found.left[0].0));
    }
    Ok(0)
}
