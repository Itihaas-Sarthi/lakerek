// import "fast.c"    import "fast.cpp"    import "fast.rs"    import "fast.js" (on pages)
// Reads the functions in the file, works out what they take and give back, and lets Lakerek use them
// like its own. C and C++ are made into a small library that's packed inside the finished program.
use crate::*;
use std::cell::RefCell;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum K {
    Num,
    Bool,
    Text,
    Nums,  // a list of numbers
    Texts, // a list of text (Rust only)
    Nothing,
    Any, // JavaScript: whatever is handed over
}
#[derive(Clone, Debug)]
pub struct Input {
    pub kind: K,
    ty: String,     // what it's called over there
    size: String,   // C lists: the type of the number that says how long the list is
    fixed: bool,    // const: the list can't be changed by the function
}
#[derive(Clone, Debug)]
pub struct Foreign {
    pub name: String,
    pub file: usize,
    pub inputs: Vec<Input>,
    pub gives: K,
    gives_ty: String,
    pub why_not: String, // what makes it unusable, if anything
}
#[derive(Clone, Debug)]
pub struct File {
    pub path: PathBuf,
    pub lang: &'static str, // c, cpp, rs, js
    pub line: usize,
    pub text: String,
}
thread_local! {
    pub static FILES: RefCell<Vec<File>> = RefCell::new(Vec::new());
    pub static USED: RefCell<HashSet<String>> = RefCell::new(HashSet::new()); // the ones the program really uses
    pub static FNS: RefCell<HashMap<String, Foreign>> = RefCell::new(HashMap::new());
}

pub fn lang_of(name: &str) -> Option<&'static str> {
    let end = name.rsplit_once('.')?.1.to_lowercase();
    Some(match end.as_str() {
        "c" => "c",
        "cpp" | "cc" | "cxx" => "cpp",
        "rs" => "rs",
        "js" | "mjs" => "js",
        _ => return None,
    })
}
pub fn reset() {
    FILES.with(|f| f.borrow_mut().clear());
    FNS.with(|f| f.borrow_mut().clear());
}
pub fn find(n: &str) -> Option<Foreign> {
    FNS.with(|f| f.borrow().get(n).cloned())
}

pub fn add(path: PathBuf, lang: &'static str, line: usize) -> Result<(), Diag> {
    let text = std::fs::read_to_string(&path).map_err(|_| dg(line, format!("I can't open \"{}\".", path.display()), "check the file is there, next to this one.").stop())?;
    let k = FILES.with(|f| f.borrow().len());
    let found = match lang {
        "rs" => rust_functions(&text, k),
        "js" => js_functions(&text, k),
        _ => c_functions(&text, k),
    };
    if found.is_empty() {
        let how = match lang { "rs" => "like: pub fn double(x: f64) -> f64 { x * 2.0 }", "js" => "like: /** @returns {number} */ function double(x) { return x * 2 }", _ => "like: double twice(double x) { return x * 2; }" };
        return Err(dg(line, format!("I couldn't find any functions in \"{}\".", path.file_name().map_or(String::new(), |n| n.to_string_lossy().into())), how).stop());
    }
    FNS.with(|m| {
        let mut m = m.borrow_mut();
        for f in found {
            m.entry(f.name.to_lowercase()).or_insert(f);
        }
    });
    FILES.with(|f| f.borrow_mut().push(File { path, lang, line, text }));
    Ok(())
}

// ---- reading the functions ----
// the text with its notes, quotes and #lines blanked out, so only code is left
fn bare(src: &str, c_like: bool) -> String {
    let c: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    let mut start = true;
    while i < c.len() {
        let two = (c[i], c.get(i + 1).copied().unwrap_or(' '));
        if two == ('/', '/') {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if two == ('/', '*') {
            i += 2;
            while i < c.len() && !(c[i] == '*' && c.get(i + 1) == Some(&'/')) {
                i += 1;
            }
            i += 2;
            out.push(' ');
            continue;
        }
        if start && c[i] == '#' && c_like {
            while i < c.len() && c[i] != '\n' {
                i += if c[i] == '\\' { 2 } else { 1 };
            }
            continue;
        }
        if c[i] == '"' || (c[i] == '\'' && c_like) || (c[i] == '\'' && c.get(i + 2) == Some(&'\'')) {
            let q = c[i];
            i += 1;
            while i < c.len() && c[i] != q {
                i += if c[i] == '\\' { 2 } else { 1 };
            }
            i += 1;
            out.push_str("\"\"");
            start = false;
            continue;
        }
        if c[i] == '\n' {
            start = true;
        } else if !c[i].is_whitespace() {
            start = false;
        }
        out.push(c[i]);
        i += 1;
    }
    out
}
fn words(t: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut glue = false;
    for ch in t.chars() {
        if ch.is_alphanumeric() || ch == '_' {
            if glue { out.last_mut().unwrap().push(ch) } else { out.push(ch.to_string()) }
            glue = true;
        } else {
            glue = false;
            if !ch.is_whitespace() {
                out.push(ch.to_string());
            }
        }
    }
    out
}
fn split_top(t: &str) -> Vec<String> {
    let (mut out, mut d) = (vec![String::new()], 0);
    for ch in t.chars() {
        match ch {
            '<' | '(' | '[' | '{' => d += 1,
            '>' | ')' | ']' | '}' => d -= 1,
            ',' if d == 0 => {
                out.push(String::new());
                continue;
            }
            _ => {}
        }
        out.last_mut().unwrap().push(ch);
    }
    out.into_iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

const C_NUMS: &[&str] = &[
    "int", "double", "float", "long", "short", "unsigned", "signed", "size_t", "int8_t", "int16_t", "int32_t", "int64_t", "uint8_t", "uint16_t", "uint32_t", "uint64_t", "char", "__int64",
];
// a C type without its name: what it is in Lakerek, and its plain type
fn c_kind(w: &[String], cpp: bool) -> Option<(K, String, bool)> {
    let fixed = w.iter().any(|x| x == "const");
    let w: Vec<&str> = w.iter().map(|x| x.as_str()).filter(|x| !matches!(*x, "const" | "extern" | "inline" | "constexpr" | "restrict" | "__restrict" | "register" | "volatile" | "std" | ":")).collect();
    let stars = w.iter().filter(|x| **x == "*").count();
    let amp = w.contains(&"&");
    let base: Vec<&str> = w.iter().copied().filter(|x| *x != "*" && *x != "&").collect();
    let nums = |b: &[&str]| !b.is_empty() && b.iter().all(|x| C_NUMS.contains(x));
    if cpp && (base == ["string"] || base == ["string_view"]) && stars == 0 {
        return Some((K::Text, if amp && !fixed { "std::string&".into() } else { "std::string".into() }, fixed || !amp));
    }
    if cpp && base.first() == Some(&"vector") && base.get(1) == Some(&"<") && base.last() == Some(&">") && stars == 0 && nums(&base[2..base.len() - 1]) {
        return Some((K::Nums, format!("std::vector<{}>", base[2..base.len() - 1].join(" ")), fixed || !amp));
    }
    if amp {
        return None;
    }
    match (stars, base.as_slice()) {
        (0, ["void"]) => Some((K::Nothing, "void".into(), true)),
        (0, ["bool"] | ["_Bool"]) => Some((K::Bool, base[0].into(), true)),
        (1, ["char"]) => Some((K::Text, "char*".into(), fixed)),
        (0, b) if nums(b) => Some((K::Num, b.join(" "), true)),
        (1, b) if nums(b) => Some((K::Nums, b.join(" "), fixed)),
        _ => None,
    }
}
fn c_functions(src: &str, file: usize) -> Vec<Foreign> {
    let code = bare(src, true);
    let mut out: Vec<Foreign> = Vec::new();
    let mut chunk = String::new();
    let mut deep = 0;
    let mut open_c = 0; // inside  extern "C" { }
    for ch in code.chars() {
        match ch {
            '{' => {
                if deep == 0 {
                    let w = words(&chunk);
                    if w == ["extern", "\"", "\""] {
                        open_c += 1;
                        chunk.clear();
                        continue;
                    }
                    if let Some(f) = c_function(&chunk, file) {
                        if !out.iter().any(|x| x.name == f.name) {
                            out.push(f);
                        }
                    }
                    chunk.clear();
                }
                deep += 1;
            }
            '}' => {
                if deep == 0 { open_c -= (open_c > 0) as i32 } else { deep -= 1 }
                chunk.clear();
            }
            ';' if deep == 0 => chunk.clear(),
            _ if deep == 0 => chunk.push(ch),
            _ => {}
        }
    }
    out
}
fn c_function(head: &str, file: usize) -> Option<Foreign> {
    let head = head.trim().replace("extern \"\"", " ");
    let head = head.trim().trim_end_matches("noexcept").trim();
    let a = head.find('(')?;
    if !head.ends_with(')') {
        return None;
    }
    let before = words(&head[..a]);
    let name = before.last()?.clone();
    let gives = &before[..before.len() - 1];
    if gives.is_empty() || name == "main" || gives.iter().any(|x| matches!(x.as_str(), "static" | "template" | "struct" | "class" | "enum" | "namespace" | "operator" | "=" | "typedef" | "union")) || !name.chars().next()?.is_alphabetic() || name == "operator" {
        return None;
    }
    if before.len() > 3 && before[before.len() - 2] == ":" && before[before.len() - 3] == ":" {
        return None; // Thing::function
    }
    let mut f = Foreign { name, file, inputs: Vec::new(), gives: K::Nothing, gives_ty: String::new(), why_not: String::new() };
    match c_kind(gives, true) {
        Some((K::Nums, t, _)) if !t.starts_with("std") => f.why_not = format!("gives back `{}*`, and nothing says how long that list is", t),
        Some((k, t, _)) => (f.gives, f.gives_ty) = (k, t),
        None => f.why_not = format!("gives back `{}`", gives.join(" ").replace(" :: ", "::")),
    }
    let ps = split_top(&head[a + 1..head.len() - 1]);
    let mut k = 0;
    while k < ps.len() {
        let p = ps[k].split('=').next().unwrap_or("").trim();
        k += 1;
        if p == "void" {
            continue;
        }
        let mut w = words(p);
        let mut list = false;
        while w.last().map_or(false, |x| x == "]") {
            let at = w.iter().rposition(|x| x == "[").unwrap_or(0);
            w.truncate(at);
            list = true;
        }
        // the last word is its name, unless the type is all there is
        let named = w.len() > 1 && w.last().map_or(false, |x| x.chars().next().map_or(false, |c| c.is_alphabetic() || c == '_') && !C_NUMS.contains(&x.as_str()) && x != "bool" && x != "string");
        if named {
            w.pop();
        }
        if list {
            w.push("*".into());
        }
        match c_kind(&w, true) {
            Some((K::Nums, t, fixed)) if !t.starts_with("std") => {
                // double *nums, int n
                let next = ps.get(k).and_then(|n| {
                    let mut w = words(n);
                    if w.len() > 1 { w.pop(); }
                    c_kind(&w, true).filter(|x| x.0 == K::Num)
                });
                match next {
                    Some((_, size, _)) => {
                        k += 1;
                        f.inputs.push(Input { kind: K::Nums, ty: t, size, fixed });
                    }
                    None => f.why_not = format!("takes a list (`{}*`) without its length right after it", t),
                }
            }
            Some((K::Nothing, ..)) | None => f.why_not = format!("takes `{}`", w.join(" ").replace(" :: ", "::")),
            Some((kind, ty, fixed)) => f.inputs.push(Input { kind, ty, size: String::new(), fixed }),
        }
    }
    Some(f)
}

fn r_kind(t: &str) -> Option<(K, String, bool)> {
    let t = t.trim();
    let n = |x: &str| matches!(x, "f64" | "f32" | "i8" | "i16" | "i32" | "i64" | "i128" | "isize" | "u8" | "u16" | "u32" | "u64" | "u128" | "usize");
    let plain = t.replace("std::string::", "").replace("std::vec::", "");
    let p = plain.trim_start_matches('&').trim_start_matches("'static ").trim();
    let (m, p) = p.strip_prefix("mut ").map_or((false, p), |x| (true, x.trim()));
    let inner = p.strip_prefix("Vec<").and_then(|x| x.strip_suffix('>')).or_else(|| p.strip_prefix('[').and_then(|x| x.strip_suffix(']'))).map(|x| x.trim());
    Some(match (p, inner) {
        ("bool", _) if p == plain => (K::Bool, p.into(), true),
        ("str" | "String", _) if !m => (K::Text, plain.clone(), true),
        (_, Some(x)) if n(x) => (K::Nums, plain.clone(), !m),
        (_, Some("String" | "&str")) if !m => (K::Texts, plain.clone(), true),
        (x, None) if n(x) && p == plain => (K::Num, p.into(), true),
        _ => return None,
    })
}
fn rust_functions(src: &str, file: usize) -> Vec<Foreign> {
    let code = bare(src, false);
    let mut out = Vec::new();
    let mut deep = 0;
    let c: Vec<char> = code.chars().collect();
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '{' => deep += 1,
            '}' => deep -= 1,
            'p' if deep == 0 && c[i..].iter().take(7).collect::<String>() == "pub fn " && (i == 0 || !c[i - 1].is_alphanumeric()) => {
                let mut j = i + 7;
                while j < c.len() && c[j] != '{' {
                    j += 1;
                }
                let head: String = c[i + 7..j].iter().collect();
                i = j;
                if let Some(f) = rust_function(head.trim(), file) {
                    out.push(f);
                }
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    out
}
fn rust_function(head: &str, file: usize) -> Option<Foreign> {
    let a = head.find('(')?;
    let mut f = Foreign { name: head[..a].trim().to_string(), file, inputs: Vec::new(), gives: K::Nothing, gives_ty: String::new(), why_not: String::new() };
    if f.name.contains('<') {
        f.name = f.name.split('<').next()?.trim().to_string();
        f.why_not = "is written for any type (`<T>`)".into();
    }
    let mut d = 0;
    let z = head[a..].char_indices().find(|(_, ch)| {
        d += (*ch == '(') as i32 - (*ch == ')') as i32;
        d == 0
    })?.0 + a;
    if let Some((_, t)) = head[z..].split_once("->") {
        match r_kind(t.split(" where ").next()?.trim()) {
            Some((k, t, _)) if !t.starts_with('&') || k == K::Text => (f.gives, f.gives_ty) = (k, t),
            _ => f.why_not = format!("gives back `{}`", t.trim()),
        }
    }
    for p in split_top(&head[a + 1..z]) {
        let t = p.split_once(':').map_or("self", |x| x.1).trim().to_string();
        match r_kind(&t) {
            Some((kind, ty, fixed)) => f.inputs.push(Input { kind, ty, size: String::new(), fixed }),
            None => f.why_not = format!("takes `{}`", t),
        }
    }
    Some(f)
}
// JavaScript doesn't say what a function gives back, so the note above it has to:  /** @returns {number} */
fn js_functions(src: &str, file: usize) -> Vec<Foreign> {
    let mut out: Vec<Foreign> = Vec::new();
    let mut from = 0;
    let mut last = 0;
    // a file that says what it gives out keeps the rest to itself
    let picky = src.lines().any(|l| l.trim_start().starts_with("export function ") || l.contains("*/ export function ") || l.trim_start().starts_with("export async function "));
    while let Some(k) = src[from..].find("function ") {
        let at = from + k;
        from = at + 9;
        let line = src[..at].rfind('\n').map_or(0, |x| x + 1);
        let before = src[line..at].trim();
        if !matches!(before, "" | "export" | "async" | "export async") && !before.ends_with("*/") {
            continue;
        }
        if picky && !before.contains("export") {
            continue;
        }
        let rest = &src[from..];
        let (Some(a), Some(z)) = (rest.find('('), rest.find(')')) else { continue };
        let name = rest[..a].trim().to_string();
        if name.is_empty() || a > z || !name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$') {
            continue;
        }
        let note = &src[last..at];
        last = at;
        let mut f = Foreign { name, file, inputs: Vec::new(), gives: K::Nothing, gives_ty: String::new(), why_not: String::new() };
        let note = note.rfind("/**").map_or("", |x| &note[x..]);
        let gives = note.split_once("@returns").or_else(|| note.split_once("@return")).and_then(|x| x.1.split_once('{')).and_then(|x| x.1.split_once('}')).map(|x| x.0.trim().to_lowercase());
        match gives.as_deref() {
            Some("number") => f.gives = K::Num,
            Some("string") => f.gives = K::Text,
            Some("boolean") => f.gives = K::Bool,
            Some("number[]") => f.gives = K::Nums,
            Some("string[]") => f.gives = K::Texts,
            Some("void") => {}
            Some(x) => f.why_not = format!("gives back `{}`", x),
            None => {
                // nothing is said: fine when it never returns a value
                let body = &rest[z..rest[z..].find("\nfunction ").map_or(rest.len(), |x| z + x)];
                if body.split("return").skip(1).any(|x| !x.trim_start_matches([' ', '\t']).starts_with([';', '\n', '\r', '}'])) {
                    f.why_not = "doesn't say what it gives back. It needs a note above it, like: /** @returns {number} */".into();
                }
            }
        }
        if before.contains("async") {
            f.why_not = "is `async`, and Lakerek can't wait for it yet".into();
        }
        f.inputs = split_top(&rest[a + 1..z]).iter().map(|_| Input { kind: K::Any, ty: String::new(), size: String::new(), fixed: true }).collect();
        out.push(f);
    }
    out
}

// ---- the code that joins the two sides ----
fn num_from(x: &str, ty: &str) -> String {
    format!("({}) as {}", x, ty)
}
// the Rust that goes in the finished program
pub fn rust_side(used: &HashSet<String>) -> Result<String, Diag> {
    let files = FILES.with(|f| f.borrow().clone());
    let fns: Vec<Foreign> = FNS.with(|f| f.borrow().iter().filter(|(k, _)| used.contains(*k)).map(|x| x.1.clone()).collect());
    let mut out = String::new();
    for (k, file) in files.iter().enumerate() {
        let mut mine: Vec<&Foreign> = fns.iter().filter(|f| f.file == k).collect();
        mine.sort_by(|a, b| a.name.cmp(&b.name));
        if mine.is_empty() {
            continue;
        }
        if file.lang == "rs" {
            out += &format!("\n// {:016x}\n#[allow(warnings)]\n#[path = {:?}]\nmod native_{};\n", hash(&file.text), file.path.display().to_string().trim_start_matches(r"\\?\"), k);
            for f in &mine {
                out += &rust_bridge(f, k);
            }
        } else if file.lang != "js" {
            let lib = c_library(file, &mine)?;
            let end = lib.extension().map_or("dll".into(), |x| x.to_string_lossy().to_string());
            out += &format!("\nstatic NATIVE_{k}: &[u8] = include_bytes!({:?});\nfn native_{k}(name: &[u8]) -> *mut std::ffi::c_void {{ native_find({k}, NATIVE_{k}, {:?}, {:?}, name) }}\n", lib.display().to_string(), format!("{:016x}", hash_bytes(&std::fs::read(&lib).unwrap_or_default())), end);
            for f in &mine {
                out += &c_bridge(f, k, prints(file));
            }
        }
    }
    if out.contains("native_find(") {
        out += include_str!("prelude_native.rs");
    }
    Ok(out)
}
fn hash_bytes(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf29ce484222325, |h: u64, x| (h ^ *x as u64).wrapping_mul(0x100000001b3))
}
fn lak_ty(k: K) -> &'static str {
    match k {
        K::Num => "f64",
        K::Bool => "bool",
        K::Text => "String",
        K::Nums => "Lst<f64>",
        K::Texts => "Lst<String>",
        _ => "()",
    }
}
fn head_of(f: &Foreign) -> String {
    let ins: Vec<String> = f.inputs.iter().enumerate().map(|(i, x)| format!("a{}: {}", i, lak_ty(x.kind))).collect();
    format!("#[allow(warnings)]\nfn nf_{}({}) -> {} {{\n", f.name.to_lowercase(), ins.join(", "), lak_ty(f.gives))
}
fn rust_bridge(f: &Foreign, k: usize) -> String {
    let mut o = head_of(f);
    let mut give = Vec::new();
    let mut back = String::new();
    for (i, x) in f.inputs.iter().enumerate() {
        let of = |t: &str| t.trim_start_matches('&').trim_start_matches("mut ").trim_start_matches("Vec<").trim_start_matches('[').trim_end_matches(['>', ']']).trim().to_string();
        match x.kind {
            K::Num => give.push(num_from(&format!("a{}", i), &x.ty)),
            K::Text => give.push(if x.ty.starts_with('&') { format!("&a{}", i) } else { format!("a{}", i) }),
            K::Nums => {
                o += &format!("let mut b{i}: Vec<{}> = a{i}.borrow().iter().map(|x| *x as _).collect();\n", of(&x.ty));
                give.push(if x.ty.starts_with("&mut") { format!("&mut b{}", i) } else if x.ty.starts_with('&') { format!("&b{}", i) } else { format!("b{}", i) });
                if x.ty.starts_with("&mut") {
                    back += &format!("*a{i}.borrow_mut() = b{i}.iter().map(|x| *x as f64).collect();\n");
                }
            }
            K::Texts => {
                o += &format!("let b{i}: Vec<String> = a{i}.borrow().clone();\n");
                if of(&x.ty) == "&str" {
                    o += &format!("let b{i}: Vec<&str> = b{i}.iter().map(|x| x.as_str()).collect();\n");
                }
                give.push(if x.ty.starts_with('&') { format!("&b{}", i) } else { format!("b{}", i) });
            }
            _ => give.push(format!("a{}", i)),
        }
    }
    o += &format!("let r = native_{}::{}({});\n{}", k, f.name, give.join(", "), back);
    o += match f.gives {
        K::Num => "r as f64\n",
        K::Text => "r.to_string()\n",
        K::Nums => "newlst(r.into_iter().map(|x| x as f64).collect())\n",
        K::Texts => "newlst(r.into_iter().map(|x| x.to_string()).collect())\n",
        K::Bool => "r\n",
        _ => "",
    };
    o + "}\n"
}
fn c_bridge(f: &Foreign, k: usize, prints: bool) -> String {
    let mut o = head_of(f);
    let (mut tys, mut give, mut back) = (Vec::new(), Vec::new(), String::new());
    for (i, x) in f.inputs.iter().enumerate() {
        match x.kind {
            K::Text => {
                o += &format!("let b{i} = native_text(&a{i});\n");
                tys.push("*const std::ffi::c_char");
                give.push(format!("b{}.as_ptr()", i));
            }
            K::Nums => {
                o += &format!("let mut b{i}: Vec<f64> = a{i}.borrow().clone();\n");
                tys.push("*mut f64");
                tys.push("f64");
                give.push(format!("b{i}.as_mut_ptr(), b{i}.len() as f64"));
                if !x.fixed {
                    back += &format!("*a{i}.borrow_mut() = b{i};\n");
                }
            }
            _ => {
                tys.push("f64");
                give.push(if x.kind == K::Bool { format!("a{} as i32 as f64", i) } else { format!("a{}", i) });
            }
        }
    }
    let gives = match f.gives {
        K::Text => "*const std::ffi::c_char",
        K::Nums => {
            tys.push("*mut f64");
            give.push("&mut much".into());
            o += "let mut much = 0f64;\n";
            "*const f64"
        }
        K::Nothing => "()",
        _ => "f64",
    };
    o += &format!("static F: std::sync::OnceLock<usize> = std::sync::OnceLock::new();\nlet f: extern \"C\" fn({}) -> {} = unsafe {{ std::mem::transmute(*F.get_or_init(|| native_{}(b\"lak_{}\\0\") as usize)) }};\n", tys.join(", "), gives, k, f.name);
    o += &format!("{}let r = f({});\n", if prints { "flush_out();\n" } else { "" }, give.join(", "));
    // take the answer before anything it could point at goes away
    o += match f.gives {
        K::Text => "let r = if r.is_null() { String::new() } else { unsafe { std::ffi::CStr::from_ptr(r) }.to_string_lossy().into_owned() };\n",
        K::Nums => "let r = newlst(if r.is_null() { Vec::new() } else { unsafe { std::slice::from_raw_parts(r, much as usize) }.to_vec() });\n",
        K::Bool => "let r = r != 0.0;\n",
        _ => "",
    };
    o + &back + "r\n}\n"
}

// the JavaScript that goes in the page
pub fn js_side() -> String {
    let files = FILES.with(|f| f.borrow().clone());
    let mut out = String::new();
    for (k, file) in files.iter().enumerate().filter(|x| x.1.lang == "js") {
        let mut names: Vec<String> = FNS.with(|f| f.borrow().values().filter(|f| f.file == k).map(|f| f.name.clone()).collect());
        names.sort();
        let text: Vec<String> = file.text.lines().map(|l| l.strip_prefix("export default ").or(l.strip_prefix("export ")).unwrap_or(l).to_string()).collect();
        out += &format!("const native_{} = (() => {{\n{}\nreturn {{ {} }};\n}})();\n", k, text.join("\n"), names.join(", "));
    }
    out
}

// ---- making the library ----
enum Maker {
    Cl(PathBuf, Vec<(&'static str, String)>),
    Gcc(PathBuf, Vec<&'static str>),
}
fn newest(dir: PathBuf) -> Option<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    let num = |p: &PathBuf| -> Vec<u64> { p.file_name().map_or(String::new(), |n| n.to_string_lossy().into()).split('.').filter_map(|x| x.parse().ok()).collect() };
    v.sort_by(|a, b| num(a).cmp(&num(b)));
    v.pop()
}
fn maker(cpp: bool) -> Option<Maker> {
    let works = |c: &str| Command::new(c).arg("--version").output().map_or(false, |o| o.status.success());
    for c in if cpp { ["g++", "clang++", "c++"] } else { ["gcc", "clang", "cc"] } {
        if works(c) {
            return Some(Maker::Gcc(c.into(), vec![]));
        }
    }
    if works_zig() {
        return Some(Maker::Gcc("zig".into(), vec![if cpp { "c++" } else { "cc" }]));
    }
    if !cfg!(windows) {
        return None;
    }
    // Visual Studio or its Build Tools: any year, any edition
    for root in ["ProgramFiles", "ProgramFiles(x86)"] {
        let Ok(r) = std::env::var(root) else { continue };
        let vs = Path::new(&r).join("Microsoft Visual Studio");
        let mut years: Vec<PathBuf> = std::fs::read_dir(&vs).into_iter().flatten().flatten().map(|e| e.path()).collect();
        years.sort();
        for y in years.into_iter().rev() {
            for ed in std::fs::read_dir(&y).into_iter().flatten().flatten().map(|e| e.path()) {
                let Some(vc) = newest(ed.join("VC/Tools/MSVC")) else { continue };
                let cl = vc.join("bin/Hostx64/x64/cl.exe");
                let Some(kit) = std::env::var("ProgramFiles(x86)").ok().map(|p| Path::new(&p).join("Windows Kits/10")) else { continue };
                let (Some(inc), Some(lib)) = (newest(kit.join("Include")), newest(kit.join("Lib"))) else { continue };
                if !cl.is_file() {
                    continue;
                }
                let j = |v: Vec<PathBuf>| v.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(";");
                return Some(Maker::Cl(cl, vec![
                    ("INCLUDE", j(vec![vc.join("include"), inc.join("ucrt"), inc.join("um"), inc.join("shared"), inc.join("winrt")])),
                    ("LIB", j(vec![vc.join("lib/x64"), lib.join("ucrt/x64"), lib.join("um/x64")])),
                ]));
            }
        }
    }
    None
}
fn works_zig() -> bool {
    Command::new("zig").arg("version").output().map_or(false, |o| o.status.success())
}
// the file, and every file of the same project it includes
fn with_includes(path: &Path, text: &str, seen: &mut Vec<PathBuf>, out: &mut String) {
    out.push_str(text);
    for l in text.lines() {
        let Some(n) = l.trim().strip_prefix('#').and_then(|l| l.trim().strip_prefix("include")).and_then(|l| l.trim().strip_prefix('"')).and_then(|l| l.split('"').next()) else { continue };
        let p = path.parent().unwrap_or(Path::new("")).join(n);
        if !seen.contains(&p) {
            seen.push(p.clone());
            if let Ok(t) = std::fs::read_to_string(&p) {
                with_includes(&p, &t, seen, out);
            }
        }
    }
}
// does this file write on the screen itself?
fn prints(file: &File) -> bool {
    ["printf", "puts", "putchar", "cout", "fwrite"].iter().any(|x| file.text.contains(x))
}
fn c_library(file: &File, fns: &[&Foreign]) -> Result<PathBuf, Diag> {
    let cpp = file.lang == "cpp";
    let at = file.path.display().to_string().trim_start_matches(r"\\?\").replace('\\', "/");
    let short = file.path.file_name().map_or(String::new(), |n| n.to_string_lossy().into());
    // what it prints has to come out in the right order with what Lakerek prints
    let prints = prints(file);
    let mut w = String::from("#ifdef _WIN32\n#define LAK_OUT __declspec(dllexport)\n#else\n#define LAK_OUT __attribute__((visibility(\"default\")))\n#endif\n#include <stdlib.h>\n#include <stdio.h>\n");
    if cpp {
        w += "#include <string>\n#include <vector>\n";
    }
    w += &format!("#define main lak_not_this_main\n#include \"{}\"\n#undef main\n", at);
    if cpp {
        w += "extern \"C\" {\n";
    }
    for f in fns {
        w += &c_wrapper(f, prints);
    }
    if cpp {
        w += "}\n";
    }
    let mut all = String::new();
    with_includes(&file.path, &file.text, &mut Vec::new(), &mut all);
    let dir = std::env::temp_dir().join("lakerek-cache");
    let _ = std::fs::create_dir_all(&dir);
    let id = format!("c{:016x}", hash(&(w.clone() + &all)));
    let lib = dir.join(format!("{}.{}", id, std::env::consts::DLL_EXTENSION));
    if lib.is_file() {
        return Ok(lib);
    }
    let Some(m) = maker(cpp) else {
        let get = if cfg!(windows) { "get one with:  winget install Microsoft.VisualStudio.2022.BuildTools  and tick C++" } else if cfg!(target_os = "macos") { "get one with:  xcode-select --install" } else { "get one with:  sudo apt install build-essential" };
        return Err(dg(file.line, format!("\"{}\" needs a {} compiler, and this computer doesn't have one.", short, if cpp { "C++" } else { "C" }), get).stop());
    };
    let src = dir.join(format!("{}.{}", id, if cpp { "cpp" } else { "c" }));
    let trouble = |e: std::io::Error| dg(file.line, format!("I couldn't make \"{}\": {}", short, e), "try again.").stop();
    std::fs::write(&src, &w).map_err(trouble)?;
    let made = dir.join(format!("{}-{}.tmp", id, std::process::id()));
    let out = match &m {
        Maker::Cl(cl, envs) => {
            let mut c = Command::new(cl);
            c.current_dir(&dir).envs(envs.iter().map(|x| (x.0, &x.1)));
            c.args(["/nologo", "/LD", "/O2", "/MT", "/utf-8", "/W0", if cpp { "/std:c++20" } else { "/std:c17" }]);
            if cpp {
                c.arg("/EHsc");
            }
            c.arg(&src).arg(format!("/Fo{}.obj", id)).arg(format!("/Fe{}", made.display())).args(["/link", "/NOLOGO", "/NOIMPLIB", "/NOEXP"]);
            c.output()
        }
        Maker::Gcc(g, first) => {
            let mut c = Command::new(g);
            c.args(first).args(["-shared", "-O2", "-fPIC", "-w"]);
            if cpp {
                c.arg("-std=c++20");
            }
            if cfg!(windows) {
                c.arg("-static");
            }
            c.arg("-o").arg(&made).arg(&src).arg("-lm");
            c.output()
        }
    }
    .map_err(trouble)?;
    for end in ["obj", "exp", "lib"] {
        let _ = std::fs::remove_file(dir.join(format!("{}.{}", id, end)));
    }
    if !out.status.success() {
        let said = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        let l = said.lines().find(|l| l.contains("error")).unwrap_or("").to_string();
        // fast.c(4): error C2065: 'x': undeclared     or     fast.c:4:5: error: 'x' undeclared
        let rest = l.replace('\\', "/");
        let place: String = rest.split(&short).nth(1).unwrap_or("").chars().skip(1).take_while(|c| c.is_ascii_digit()).collect();
        let msg = rest.split("error").nth(1).unwrap_or("").trim_start_matches(|c: char| c == ':' || c == ' ').to_string();
        let msg = if msg.starts_with('C') && msg[1..].chars().take(4).all(|c| c.is_ascii_digit()) { msg.split_once(": ").map_or(msg.clone(), |x| x.1.to_string()) } else { msg };
        let where_ = if place.is_empty() { format!("There's a mistake in {}", short) } else { format!("There's a mistake in {} on line {}", short, place) };
        return Err(dg(file.line, format!("{}: {}", where_, if msg.is_empty() { said.trim().to_string() } else { msg }), "fix it in that file, then try again.").stop());
    }
    if !lib.is_file() {
        std::fs::rename(&made, &lib).map_err(trouble)?;
    }
    Ok(lib)
}
// every function goes through a small one that only uses decimals, text and lists of decimals
fn c_wrapper(f: &Foreign, prints: bool) -> String {
    let (mut ins, mut give, mut before, mut after) = (Vec::new(), Vec::new(), String::new(), String::new());
    for (i, x) in f.inputs.iter().enumerate() {
        match x.kind {
            K::Text => {
                ins.push(format!("const char* a{}", i));
                if x.ty == "std::string&" {
                    before += &format!("std::string t{i}(a{i}); ");
                    give.push(format!("t{}", i));
                } else {
                    give.push(if x.ty == "char*" { format!("(char*)a{}", i) } else { format!("std::string(a{})", i) });
                }
            }
            K::Nums => {
                ins.push(format!("double* a{i}, double n{i}"));
                if x.ty.starts_with("std") {
                    before += &format!("{} v{i}(a{i}, a{i} + (size_t)n{i}); ", x.ty);
                    give.push(format!("v{}", i));
                    if !x.fixed {
                        after += &format!("for (size_t i = 0; i < (size_t)n{i} && i < v{i}.size(); i++) a{i}[i] = (double)v{i}[i]; ");
                    }
                } else if x.ty == "double" {
                    give.push(format!("a{i}, ({})n{i}", x.size));
                } else {
                    before += &format!("{t}* v{i} = ({t}*)malloc(((size_t)n{i} + 1) * sizeof({t})); for (size_t i = 0; i < (size_t)n{i}; i++) v{i}[i] = ({t})a{i}[i]; ", t = x.ty);
                    give.push(format!("v{i}, ({})n{i}", x.size));
                    if !x.fixed {
                        after += &format!("for (size_t i = 0; i < (size_t)n{i}; i++) a{i}[i] = (double)v{i}[i]; ");
                    }
                    after += &format!("free(v{i}); ");
                }
            }
            _ => {
                ins.push(format!("double a{}", i));
                // through a long long first, so big and minus numbers survive the trip to an int
                let whole = !x.ty.contains("double") && !x.ty.contains("float") && x.kind == K::Num;
                give.push(if x.kind == K::Bool { format!("a{} != 0", i) } else if whole { format!("({})(long long)a{}", x.ty, i) } else { format!("({})a{}", x.ty, i) });
            }
        }
    }
    if prints {
        after += "fflush(stdout); ";
    }
    let call = format!("{}({})", f.name, give.join(", "));
    let (ty, body) = match f.gives {
        K::Nothing => ("void", format!("{}; {}", call, after)),
        K::Text if f.gives_ty.starts_with("std") => ("const char*", format!("static thread_local std::string r; r = {}; {}return r.c_str();", call, after)),
        K::Text => ("const char*", format!("const char* r = (const char*){}; {}return r;", call, after)),
        K::Nums => {
            ins.push("double* much".into());
            ("const double*", format!("static thread_local std::vector<double> r; auto got = {}; r.assign(got.begin(), got.end()); {}*much = (double)r.size(); return r.data();", call, after))
        }
        K::Bool => ("double", format!("double r = {} ? 1 : 0; {}return r;", call, after)),
        _ => ("double", format!("double r = (double){}; {}return r;", call, after)),
    };
    format!("LAK_OUT {} lak_{}({}) {{ {}{} }}\n", ty, f.name, if ins.is_empty() { "void".to_string() } else { ins.join(", ") }, before, body)
}
