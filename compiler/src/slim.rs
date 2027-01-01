// Leaves out the ready-made Rust code a program doesn't use, before Rust reads it. Rust checks every line it's given, also the
// ones nobody uses, and that took most of the wait before a small program started.
// Something stays when its name is said anywhere in what stays. So too much can stay, but what's left out was never used, and
// the finished program is the same. If Rust ever refuses the shorter text, the whole text is used (see native_as).
use std::collections::HashMap;

#[derive(PartialEq, Clone, Copy)]
enum What { Always, Name, Kind, Trait, Impl, Group }
struct Item {
    what: What,
    text: (usize, usize),    // all of it, or for a group only its first line, up to and with the {
    names: Vec<u32>,         // it stays when one of these is said...
    needs: Vec<u32>,         // ...and, for an impl, when these kinds stay
    says: Vec<u32>,          // the names it says itself
    inside: Option<usize>,   // the group it's in
}

struct Reader<'a> { s: &'a [u8], ids: HashMap<&'a [u8], u32> }
fn letter(c: u8) -> bool { c.is_ascii_alphanumeric() || c == b'_' || c >= 128 }

impl<'a> Reader<'a> {
    fn id(&mut self, w: &'a [u8]) -> u32 { let n = self.ids.len() as u32; *self.ids.entry(w).or_insert(n) }
    fn word_end(&self, mut i: usize) -> usize { while i < self.s.len() && letter(self.s[i]) { i += 1; } i }
    // past spaces and comments
    fn skip(&self, mut i: usize) -> usize {
        let s = self.s;
        loop {
            while i < s.len() && s[i].is_ascii_whitespace() { i += 1; }
            if s[i.min(s.len())..].starts_with(b"//") { while i < s.len() && s[i] != b'\n' { i += 1; } }
            else if s[i.min(s.len())..].starts_with(b"/*") {
                let mut deep = 0;
                while i < s.len() {
                    if s[i..].starts_with(b"/*") { deep += 1; i += 2; } else if s[i..].starts_with(b"*/") { deep -= 1; i += 2; if deep == 0 { break; } } else { i += 1; }
                }
            } else { return i; }
        }
    }
    // text, one letter, or 'name: where it ends, if one starts here
    fn quoted(&self, i: usize) -> Option<usize> {
        let s = self.s;
        match s[i] {
            b'"' => { let mut j = i + 1; while j < s.len() && s[j] != b'"' { j += if s[j] == b'\\' { 2 } else { 1 }; } Some(j + 1) }
            b'\'' => {
                if s.get(i + 1) == Some(&b'\\') { let mut j = i + 3; while j < s.len() && s[j] != b'\'' { j += 1; } return Some(j + 1); }
                let wide = match s.get(i + 1) { Some(c) if *c >= 0xf0 => 4, Some(c) if *c >= 0xe0 => 3, Some(c) if *c >= 0xc0 => 2, _ => 1 };
                if s.get(i + 1 + wide) == Some(&b'\'') { Some(i + 2 + wide) } else { Some(self.word_end(i + 1)) }
            }
            _ => None,
        }
    }
    // r"..."  r#"..."#  br"..."  b"..."  c"..."  b'x'
    fn marked(&self, i: usize) -> Option<usize> {
        let s = self.s;
        let w = self.word_end(i);
        if !matches!(&s[i..w], b"r" | b"b" | b"br" | b"c" | b"cr") { return None; }
        if s[w - 1] == b'r' {
            let mut h = w;
            while s.get(h) == Some(&b'#') { h += 1; }
            if s.get(h) != Some(&b'"') { return None; }
            let close: Vec<u8> = std::iter::once(b'"').chain(std::iter::repeat(b'#').take(h - w)).collect();
            return Some(s[h + 1..].windows(close.len()).position(|x| x == close).map_or(s.len(), |p| h + 1 + p + close.len()));
        }
        if matches!(s.get(w), Some(b'"') | Some(b'\'')) { self.quoted(w) } else { None }
    }
    // {name} inside a text uses that name too
    fn in_text(&mut self, from: usize, to: usize, says: &mut Vec<u32>) {
        let s: &'a [u8] = self.s;
        for i in from..to {
            if s[i] == b'{' && s.get(i + 1).map_or(false, |c| letter(*c)) { let e = self.word_end(i + 1); let n = self.id(&s[i + 1..e]); says.push(n); }
        }
    }
    // one step: a word, a text, a sign. Gives where it ends
    fn step(&mut self, i: usize, says: &mut Vec<u32>) -> usize {
        let s: &'a [u8] = self.s;
        if letter(s[i]) {
            if let Some(e) = self.marked(i) { self.in_text(i, e.min(s.len()), says); return e; }
            let e = self.word_end(i);
            if !s[i].is_ascii_digit() { let n = self.id(&s[i..e]); says.push(n); }
            return e;
        }
        if let Some(e) = self.quoted(i) { if s[i] == b'"' { self.in_text(i, e.min(s.len()), says); } return e; }
        i + 1
    }
    // from just inside a bracket to just past the one that closes it
    fn past(&mut self, mut i: usize, says: &mut Vec<u32>) -> usize {
        let mut deep = 1;
        loop {
            i = self.skip(i);
            if i >= self.s.len() { return i; }
            match self.s[i] { b'(' | b'[' | b'{' => deep += 1, b')' | b']' | b'}' => deep -= 1, _ => {} }
            i = self.step(i, says);
            if deep == 0 { return i; }
        }
    }

    // every item from i up to the end, or to the } that closes the group they're in
    fn items(&mut self, mut i: usize, inside: Option<usize>, out: &mut Vec<Item>) -> usize {
        let s: &'a [u8] = self.s;
        loop {
            i = self.skip(i);
            if i >= s.len() { return i; }
            if s[i] == b'}' || s[i] == b')' { return i; }
            let from = i;
            let mut says = Vec::new();
            let mut always = false;
            while s[i] == b'#' {
                let own = s.get(i + 1) == Some(&b'!');
                let at = i + 1 + own as usize;
                let first = says.len();
                i = self.past(at + 1, &mut says);
                let at = &s[at..i];
                let has = |w: &[u8]| at.windows(w.len()).any(|x| x == w);
                always |= has(b"global_allocator") || has(b"no_mangle") || has(b"export_name") || has(b"link_section") || has(b"used") || has(b"path") || has(b"macro_use");
                says.truncate(if has(b"derive") || has(b"link") || has(b"cfg") || has(b"repr") || has(b"inline") { first } else { says.len() });
                i = self.skip(i);
                if own || i >= s.len() { break; }
            }
            if s[from..].starts_with(b"#!") {
                out.push(Item { what: What::Always, text: (from, i), names: vec![], needs: vec![], says, inside });
                continue;
            }
            // the words in front:  pub(crate) unsafe extern "C" fn name
            let mut words: Vec<&'a [u8]> = Vec::new();
            let mut j = i;
            let mut extern_group = false;
            let name = loop {
                j = self.skip(j);
                if j >= s.len() { break None; }
                if s[j] == b'(' && words.last() == Some(&&b"pub"[..]) { j = self.past(j + 1, &mut Vec::new()); continue; }
                if s[j] == b'"' { j = self.quoted(j).unwrap(); continue; }
                if s[j] == b'{' && words.last() == Some(&&b"extern"[..]) { extern_group = true; break None; }
                if !letter(s[j]) { break None; }
                let e = self.word_end(j);
                let w = &s[j..e];
                let last = words.last().copied().unwrap_or(b"");
                if matches!(last, b"fn" | b"struct" | b"enum" | b"union" | b"trait" | b"type" | b"mod" | b"static" | b"const") && !matches!(w, b"fn" | b"mut" | b"unsafe" | b"extern" | b"async") || last == b"mut" && words.contains(&&b"static"[..]) { break Some(w); }
                if matches!(last, b"impl" | b"use") { break None; }
                words.push(w);
                j = e;
                if s.get(e) == Some(&b'!') { break None; }
                if w == b"impl" || w == b"use" { break None; }
            };
            let head = words.last().copied().unwrap_or(b"");
            let named = words.iter().rev().find(|w| ***w != *b"mut").copied().unwrap_or(b"");
            // a macro used here:  thread_local! { static A... }   or   macro_rules! name {...}
            if name.is_none() && !extern_group && s.get(j) == Some(&b'!') {
                let mut k = self.skip(j + 1);
                let mut names = Vec::new();
                if head == b"macro_rules" { let e = self.word_end(k); names.push(self.id(&s[k..e])); k = self.skip(e); }
                if k >= s.len() { return k; }
                if head == b"thread_local" {
                    let me = out.len();
                    out.push(Item { what: What::Group, text: (from, k + 1), names: vec![], needs: vec![], says, inside });
                    i = self.items(k + 1, Some(me), out) + 1;
                } else {
                    i = self.past(k + 1, &mut says);
                    out.push(Item { what: if names.is_empty() || always { What::Always } else { What::Name }, text: (from, i), names, needs: vec![], says, inside });
                }
                let e = self.skip(i);
                if s.get(e) == Some(&b';') { if let Some(x) = out.iter_mut().rev().find(|x| x.inside == inside) { if x.what != What::Group { x.text.1 = e + 1; } } i = e + 1; }
                continue;
            }
            if extern_group {
                let me = out.len();
                out.push(Item { what: if always { What::Always } else { What::Group }, text: (from, j + 1), names: vec![], needs: vec![], says, inside });
                i = self.items(j + 1, Some(me), out) + 1;
                continue;
            }
            if head == b"impl" {
                // impl<T: Show> Show for Lst<T> where ... {
                let mut k = self.skip(j);
                if s.get(k) == Some(&b'<') {
                    let mut deep = 0;
                    loop {
                        k = self.skip(k);
                        if k >= s.len() { return k; }
                        if s[k] == b'<' { deep += 1; }
                        if s[k] == b'>' && s[k - 1] != b'-' { deep -= 1; }
                        k = self.step(k, &mut says);
                        if deep == 0 { break; }
                    }
                }
                let (mut needs, mut whole, mut bounds, mut is_for) = (Vec::new(), Vec::new(), false, false);
                loop {
                    k = self.skip(k);
                    if k >= s.len() { return k; }
                    if s[k] == b'{' { break; }
                    let e = self.word_end(k);
                    if &s[k..e] == b"where" { bounds = true; }
                    if &s[k..e] == b"for" && !bounds { is_for = true; }
                    k = self.step(k, if bounds { &mut whole } else { &mut needs });
                }
                says.extend(whole);
                let me = out.len();
                if is_for || always {
                    says.extend(&needs);
                    i = self.past(k + 1, &mut says);
                    out.push(Item { what: if always { What::Always } else { What::Impl }, text: (from, i), names: vec![], needs, says, inside });
                } else {
                    says.extend(&needs);
                    out.push(Item { what: What::Group, text: (from, k + 1), names: vec![], needs, says, inside });
                    i = self.items(k + 1, Some(me), out) + 1;
                }
                continue;
            }
            // everything else goes on to its ; or its }
            let till_semi = matches!(named, b"static" | b"const" | b"type" | b"use") || head == b"use";
            let mut names = Vec::new();
            if let Some(n) = name { names.push(self.id(n)); j = self.word_end(self.skip(j)); }
            let what = match (always, name, named) {
                (false, Some(b"_"), _) | (true, ..) | (_, None, _) => What::Always,
                (_, _, b"struct" | b"enum" | b"union") => What::Kind,
                (_, _, b"trait") => What::Trait,
                _ => What::Name,
            };
            let begin = j;
            loop {
                j = self.skip(j);
                if j >= s.len() { break; }
                let c = s[j];
                if c == b';' { j += 1; break; }
                if matches!(c, b')' | b'}' | b']') { break; } // the last one of a group, without its ;
                j = self.step(j, &mut says);
                if matches!(c, b'(' | b'[' | b'{') { j = self.past(j, &mut says); if c == b'{' && !till_semi { break; } }
            }
            if what == What::Trait {
                // a trait also stays when one of its words is used:  x.show()
                let t = &s[begin.min(j)..j];
                let mut at = 0;
                while let Some(p) = t[at..].windows(3).position(|x| x == b"fn ") {
                    let b = begin + at + p + 3;
                    let (b, e) = (self.skip(b), self.word_end(self.skip(b)));
                    if !letter(t[(at + p).max(1) - 1]) { names.push(self.id(&s[b..e])); }
                    at += p + 3;
                }
            }
            if j <= from { return j; }
            out.push(Item { what, text: (from, j), names, needs: vec![], says, inside });
            i = j;
        }
    }
}

pub fn slim(code: &str) -> String {
    let mut r = Reader { s: code.as_bytes(), ids: HashMap::new() };
    let mut items = Vec::new();
    let end = r.items(0, None, &mut items);
    if end < code.len() { return code.to_string(); } // something here isn't understood, so everything stays
    let main = r.id(b"main");
    let n = r.ids.len();
    let (mut said, mut kind, mut stays) = (vec![false; n], vec![true; n], vec![false; items.len()]);
    said[main as usize] = true;
    for x in &items { if matches!(x.what, What::Kind | What::Trait) { kind[x.names[0] as usize] = false; } }
    loop {
        let mut more = false;
        for k in 0..items.len() {
            if stays[k] { continue; }
            let x = &items[k];
            let fits = |x: &Item| x.needs.iter().all(|n| kind[*n as usize]);
            let yes = match x.what {
                What::Always => true,
                What::Impl => fits(x),
                What::Group => false, // it comes along with the first thing inside that stays
                _ => x.names.iter().any(|n| said[*n as usize]),
            } && x.inside.map_or(true, |g| fits(&items[g]));
            if !yes { continue; }
            more = true;
            stays[k] = true;
            let mut add = |x: &Item| for w in &x.says { said[*w as usize] = true; };
            add(x);
            if matches!(x.what, What::Kind | What::Trait) { kind[x.names[0] as usize] = true; }
            if let Some(g) = x.inside.filter(|g| !stays[*g]) { add(&items[g]); stays[g] = true; }
        }
        if !more { break; }
    }
    let mut out = String::with_capacity(code.len());
    let mut open: Option<(usize, &str)> = None; // the group that isn't closed yet, and how it closes
    for (k, x) in items.iter().enumerate() {
        if open.map_or(false, |o| x.inside != Some(o.0)) { out += open.take().unwrap().1; }
        if !stays[k] { continue; }
        let t = &code[x.text.0..x.text.1];
        out += t;
        out += "\n";
        if x.what == What::Group || x.inside.is_none() && items.get(k + 1).map_or(false, |y| y.inside == Some(k)) { open = Some((k, if t.ends_with('(') { ");\n" } else { "}\n" })); }
    }
    if let Some(o) = open { out += o.1; }
    out
}
