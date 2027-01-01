// Reads a JavaScript or TypeScript program for  lakerek convert shop.js  : words first, then the tree that convert.rs writes as Lakerek
use crate::convert::*;

#[derive(Clone, Debug, PartialEq)]
enum K {
    Name(String),
    Num(String),
    Str(String),
    Fmt(Vec<Bit>),
    Rx(String, String),
    Op(String),
    End,
}
#[derive(Clone, Debug)]
struct Tk {
    k: K,
    line: usize,
    fresh: bool, // the first word on its line
}
const OPS: &[&str] = &[">>>=", "===", "!==", "**=", "...", "<<=", ">>=", ">>>", "&&=", "||=", "??=", "=>", "==", "!=", "<=", ">=", "&&", "||", "??", "?.", "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "**", "<<", ">>", "+", "-", "*", "/", "%", "(", ")", "[", "]", "{", "}", ",", ":", ".", ";", "@", "=", "<", ">", "&", "|", "^", "~", "!", "?"];
type Rr<T> = Result<T, (usize, String)>;

fn escape(c: &[char], i: &mut usize, out: &mut String) {
    *i += 1;
    let Some(&n) = c.get(*i) else { return };
    *i += 1;
    match n {
        'n' => out.push('\n'),
        't' => out.push('\t'),
        'r' => out.push('\r'),
        '0' => out.push('\0'),
        'x' | 'u' => {
            let (from, to) = if c.get(*i) == Some(&'{') {
                let e = (*i..c.len()).find(|k| c[*k] == '}').unwrap_or(*i);
                (*i + 1, e)
            } else {
                (*i, *i + if n == 'x' { 2 } else { 4 })
            };
            let t: String = c[from.min(c.len())..to.min(c.len())].iter().collect();
            let mut v = u32::from_str_radix(&t, 16).unwrap_or(63);
            *i = to + (c.get(*i) == Some(&'{')) as usize;
            // two halves of one picture:  \ud83d\ude00
            if (0xd800..0xdc00).contains(&v) && c.get(*i) == Some(&'\\') && c.get(*i + 1) == Some(&'u') {
                let t: String = c[*i + 2..(*i + 6).min(c.len())].iter().collect();
                if let Ok(w) = u32::from_str_radix(&t, 16) {
                    v = 0x10000 + ((v - 0xd800) << 10) + (w.wrapping_sub(0xdc00) & 0x3ff);
                    *i += 6;
                }
            }
            out.push(char::from_u32(v).unwrap_or('?'));
        }
        '\n' => {}
        _ => out.push(n),
    }
}

fn words(src: &str, first: usize, notes: &mut Notes) -> Rr<Vec<Tk>> {
    let c: Vec<char> = src.chars().collect();
    let mut out: Vec<Tk> = Vec::new();
    let (mut i, mut line, mut fresh) = (0, first, true);
    if c.starts_with(&['#', '!']) {
        i = c.iter().position(|x| *x == '\n').unwrap_or(c.len());
    }
    while i < c.len() {
        let ch = c[i];
        if ch == '\n' {
            line += 1;
            i += 1;
            fresh = true;
            continue;
        }
        if ch.is_whitespace() || ch == '\u{feff}' {
            i += 1;
            continue;
        }
        if ch == '/' && c.get(i + 1) == Some(&'/') {
            let from = i + 2;
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            notes.add(line, c[from..i].iter().collect::<String>().trim(), !fresh);
            continue;
        }
        if ch == '/' && c.get(i + 1) == Some(&'*') {
            let from = i + 2;
            i = from;
            while i + 1 < c.len() && !(c[i] == '*' && c[i + 1] == '/') {
                i += 1;
            }
            let t: String = c[from..i.min(c.len())].iter().collect();
            for (k, l) in t.split('\n').enumerate() {
                let l = l.trim().trim_start_matches('*').trim();
                if !l.is_empty() {
                    notes.add(line + k, l, !fresh && k == 0);
                }
            }
            line += t.matches('\n').count();
            i += 2;
            continue;
        }
        let mut push = |out: &mut Vec<Tk>, k: K, line: usize| {
            out.push(Tk { k, line, fresh });
            fresh = false;
        };
        if ch == '"' || ch == '\'' {
            let from = line;
            let mut s = String::new();
            i += 1;
            loop {
                match c.get(i) {
                    None | Some('\n') => return Err((from, "a text that never ends".into())),
                    Some(&x) if x == ch => break,
                    Some('\\') => {
                        line += (c.get(i + 1) == Some(&'\n')) as usize;
                        escape(&c, &mut i, &mut s);
                    }
                    Some(&x) => {
                        s.push(x);
                        i += 1;
                    }
                }
            }
            i += 1;
            push(&mut out, K::Str(s), from);
            continue;
        }
        if ch == '`' {
            let from = line;
            let mut bits = Vec::new();
            let mut s = String::new();
            i += 1;
            loop {
                match c.get(i) {
                    None => return Err((from, "a text that never ends".into())),
                    Some('`') => break,
                    Some('\\') => escape(&c, &mut i, &mut s),
                    Some('$') if c.get(i + 1) == Some(&'{') => {
                        i += 2;
                        let start = i;
                        let (mut deep, mut q): (i32, Vec<char>) = (0, vec![]);
                        while i < c.len() {
                            match (q.last().copied(), c[i]) {
                                (Some(_), '\\') => i += 1,
                                (Some('`'), '$') if c.get(i + 1) == Some(&'{') => {
                                    q.push('{');
                                    i += 1;
                                }
                                (Some('{'), '}') => {
                                    q.pop();
                                }
                                (Some(x), y) if x == y => {
                                    q.pop();
                                }
                                (None | Some('{'), '\'' | '"' | '`') => q.push(c[i]),
                                (None, '{') => deep += 1,
                                (None, '}') if deep == 0 => break,
                                (None, '}') => deep -= 1,
                                _ => {}
                            }
                            i += 1;
                        }
                        if !s.is_empty() {
                            bits.push(Bit::Say(std::mem::take(&mut s)));
                        }
                        let code: String = c[start..i.min(c.len())].iter().collect();
                        let t = words(&code, line, &mut Notes::default())?;
                        line += code.matches('\n').count();
                        let mut p = P { t, p: 0, up: Vec::new(), apart: Vec::new() };
                        bits.push(Bit::Val(p.comma()?, String::new()));
                        i += 1;
                    }
                    Some(&x) => {
                        line += (x == '\n') as usize;
                        s.push(x);
                        i += 1;
                    }
                }
            }
            i += 1;
            if !s.is_empty() || bits.is_empty() {
                bits.push(Bit::Say(s));
            }
            let k = match &bits[..] { [Bit::Say(s)] => K::Str(s.clone()), _ => K::Fmt(bits) };
            push(&mut out, k, from);
            continue;
        }
        if ch.is_ascii_digit() || ch == '.' && c.get(i + 1).map_or(false, |x| x.is_ascii_digit()) {
            let from = i;
            let odd = ch == '0' && matches!(c.get(i + 1), Some('x' | 'X' | 'b' | 'B' | 'o' | 'O'));
            while i < c.len() && (c[i].is_ascii_alphanumeric() || c[i] == '_' || c[i] == '.' || matches!(c[i], '+' | '-') && !odd && matches!(c[i - 1], 'e' | 'E')) {
                i += 1;
            }
            push(&mut out, K::Num(c[from..i].iter().filter(|x| **x != '_').collect()), line);
            continue;
        }
        if ch.is_alphabetic() || matches!(ch, '_' | '$' | '#') {
            let from = i;
            i += 1;
            while i < c.len() && (c[i].is_alphanumeric() || matches!(c[i], '_' | '$')) {
                i += 1;
            }
            push(&mut out, K::Name(c[from..i].iter().collect::<String>()), line);
            continue;
        }
        // /a pattern/  or a sign for dividing?
        if ch == '/' && match out.last().map(|t| &t.k) { None => true, Some(K::Op(o)) => !matches!(o.as_str(), ")" | "]" | "}" | "++" | "--"), Some(K::Name(n)) => matches!(n.as_str(), "return" | "typeof" | "case" | "in" | "of"), _ => false } {
            let from = i + 1;
            i = from;
            let mut set = false;
            while i < c.len() && c[i] != '\n' && (c[i] != '/' || set) {
                match c[i] {
                    '\\' => i += 1,
                    '[' => set = true,
                    ']' => set = false,
                    _ => {}
                }
                i += 1;
            }
            let body: String = c[from..i.min(c.len())].iter().collect();
            i += 1;
            let f = i;
            while i < c.len() && c[i].is_alphabetic() {
                i += 1;
            }
            out.push(Tk { k: K::Rx(body, c[f.min(c.len())..i.min(c.len())].iter().collect()), line, fresh });
            fresh = false;
            continue;
        }
        let Some(op) = OPS.iter().find(|o| o.chars().enumerate().all(|(k, x)| c.get(i + k) == Some(&x))) else {
            return Err((line, format!("the sign {}", ch)));
        };
        // a ? .5 : 1
        let op = if *op == "?." && c.get(i + 2).map_or(false, |x| x.is_ascii_digit()) { "?" } else { op };
        i += op.len();
        push(&mut out, K::Op(op.to_string()), line);
    }
    out.push(Tk { k: K::End, line: line + 1, fresh: true });
    Ok(out)
}

struct P {
    t: Vec<Tk>,
    p: usize,
    up: Vec<S>, // lines that go before the one being read
    apart: Vec<(String, X)>, // inputs like ([name, score]) that are taken apart
}

pub fn read(src: &str, notes: &mut Notes) -> Rr<Vec<S>> {
    let t = words(src, 1, notes)?;
    let mut p = P { t, p: 0, up: Vec::new(), apart: Vec::new() };
    let mut out = Vec::new();
    while p.t[p.p].k != K::End {
        p.line_into(&mut out);
    }
    Ok(two_steps(out))
}
fn var(n: &str) -> X {
    X::Var(n.to_string())
}
fn call(f: X, a: Vec<X>) -> X {
    X::Call(Box::new(f), a.into_iter().map(|x| (None, x)).collect())
}
fn dot(a: X, n: &str) -> X {
    X::Dot(Box::new(a), n.to_string())
}

impl P {
    fn is_at(&self, n: usize, s: &str) -> bool {
        match self.t.get(self.p + n).map(|t| &t.k) {
            Some(K::Op(o)) => o == s,
            Some(K::Name(o)) => o == s,
            _ => false,
        }
    }
    fn is(&self, s: &str) -> bool {
        self.is_at(0, s)
    }
    fn ate(&mut self, s: &str) -> bool {
        let y = self.is(s);
        self.p += y as usize;
        y
    }
    fn at(&self) -> &Tk {
        &self.t[self.p.min(self.t.len() - 1)]
    }
    fn no<T>(&self, s: impl Into<String>) -> Rr<T> {
        Err((self.at().line, s.into()))
    }
    fn show(&self) -> String {
        match &self.at().k {
            K::Name(n) | K::Op(n) | K::Num(n) => n.clone(),
            K::End => "the end of the file".into(),
            K::Rx(..) => "a pattern".into(),
            _ => "a text".into(),
        }
    }
    fn need(&mut self, s: &str) -> Rr<()> {
        if self.ate(s) { Ok(()) } else { self.no(format!("I expected {} but found {}", s, self.show())) }
    }
    fn name(&mut self) -> Rr<String> {
        match &self.at().k {
            K::Name(n) => {
                let n = n.clone();
                self.p += 1;
                Ok(n)
            }
            _ => self.no(format!("I expected a name but found {}", self.show())),
        }
    }
    fn semi(&mut self) -> Rr<()> {
        if self.ate(";") || self.at().fresh || self.is("}") || self.at().k == K::End { Ok(()) } else { self.no(format!("I didn't expect {} here", self.show())) }
    }
    // everything up to the end of a statement I couldn't read
    fn drop_line(&mut self) {
        let mut deep = 0;
        let first = self.p;
        loop {
            match &self.t[self.p].k {
                K::End => return,
                K::Op(o) => match o.as_str() {
                    "{" | "(" | "[" => deep += 1,
                    "}" | ")" | "]" => {
                        if deep == 0 {
                            return;
                        }
                        deep -= 1;
                        if deep == 0 && o == "}" {
                            self.p += 1;
                            if self.is("else") || self.is("catch") || self.is("finally") || !self.at().fresh && !self.is(";") {
                                continue;
                            }
                            self.ate(";");
                            return;
                        }
                    }
                    ";" if deep == 0 => {
                        self.p += 1;
                        return;
                    }
                    _ => {}
                },
                _ => {}
            }
            self.p += 1;
            if deep == 0 && self.t[self.p].fresh && self.p > first {
                match &self.t[self.p].k { K::Op(o) if matches!(o.as_str(), "." | "?" | ":" | "+" | "&&" | "||" | "?.") => {} _ => return }
            }
        }
    }
    fn last(&self) -> usize {
        self.t[self.p.saturating_sub(1)].line
    }
    fn line_into(&mut self, out: &mut Vec<S>) {
        let (line, at) = (self.at().line, self.p);
        let mut mine = Vec::new();
        let up = std::mem::take(&mut self.up);
        if let Err((_, why)) = self.statement(&mut mine) {
            self.p = at;
            self.drop_line();
            if self.p == at {
                self.p += 1;
            }
            mine = vec![S { line, last: self.last().max(line), d: D::Bad(why) }];
        }
        self.up = up;
        out.extend(mine);
    }
    fn block(&mut self) -> Rr<Vec<S>> {
        let mut out = Vec::new();
        if self.ate("{") {
            while !self.is("}") {
                if self.at().k == K::End {
                    return self.no("a { that never ends");
                }
                self.line_into(&mut out);
            }
            self.p += 1;
        } else {
            self.line_into(&mut out);
        }
        Ok(out)
    }
    fn put(&self, out: &mut Vec<S>, line: usize, d: D) {
        out.push(S { line, last: self.last().max(line), d });
    }
    fn statement(&mut self, out: &mut Vec<S>) -> Rr<()> {
        let line = self.at().line;
        let word = match &self.at().k {
            K::Name(n) => n.clone(),
            K::Op(o) if o == ";" => {
                self.p += 1;
                return Ok(());
            }
            K::Op(o) if o == "{" => {
                let b = self.block()?;
                out.extend(b);
                return Ok(());
            }
            _ => String::new(),
        };
        let next_name = matches!(self.t.get(self.p + 1).map(|t| &t.k), Some(K::Name(_)));
        let d = match word.as_str() {
            "export" => {
                self.p += 1;
                self.ate("default");
                if self.is("{") || self.is("*") {
                    self.drop_line();
                    self.put(out, line, D::Pass);
                    return Ok(());
                }
                return self.statement(out);
            }
            "const" | "let" | "var" if next_name || self.is_at(1, "{") || self.is_at(1, "[") => {
                if self.is_at(1, "enum") {
                    self.p += 1;
                    return self.statement(out);
                }
                self.p += 1;
                self.declare(out, line)?;
                return self.semi();
            }
            "function" => {
                self.p += 1;
                self.ate("*");
                let name = self.name()?;
                D::Fun(self.function(name, line)?)
            }
            "async" if self.is_at(1, "function") => {
                self.p += 1;
                return self.statement(out);
            }
            "class" | "abstract" if next_name => {
                self.ate("abstract");
                self.p += 1;
                self.class(line)?
            }
            "interface" | "type" if next_name && !self.is_at(1, "of") && !self.is_at(1, "in") => {
                self.p += 1;
                let n = self.name()?;
                self.skip_angles();
                if self.ate("=") {
                    if !self.is("{") {
                        let k = self.kind()?;
                        self.ate(";");
                        self.put(out, line, D::Shape(n, vec![], Some(k)));
                        return Ok(());
                    }
                } else if self.is("extends") {
                    return self.no("an interface built on another one");
                }
                let parts = self.shape()?;
                self.ate(";");
                D::Shape(n, parts, None)
            }
            "enum" if next_name => {
                self.p += 1;
                let n = self.name()?;
                self.need("{")?;
                let mut v = Vec::new();
                while !self.ate("}") {
                    let k = self.name()?;
                    let x = if self.ate("=") { self.value()? } else { X::Num(v.len().to_string(), false) };
                    v.push((k, x));
                    self.ate(",");
                }
                D::Words(n, v)
            }
            "declare" | "namespace" if next_name => return self.no("this TypeScript line"),
            "import" if !self.is_at(1, "(") => {
                self.p += 1;
                let mut v = Vec::new();
                if let K::Str(m) = self.at().k.clone() {
                    self.p += 1;
                    v.push((m, String::new(), String::new()));
                } else {
                    self.ate("type");
                    let mut names = Vec::new();
                    while !self.is("from") {
                        if self.ate("{") {
                            while !self.ate("}") {
                                self.ate("type");
                                let n = self.name()?;
                                let a = if self.ate("as") { self.name()? } else { n.clone() };
                                names.push((n, a));
                                self.ate(",");
                            }
                        } else if self.ate("*") {
                            self.need("as")?;
                            names.push((String::new(), self.name()?));
                        } else {
                            names.push((String::new(), self.name()?));
                        }
                        self.ate(",");
                    }
                    self.p += 1;
                    let K::Str(m) = self.at().k.clone() else { return self.no("I expected the name of a file") };
                    self.p += 1;
                    v.extend(names.into_iter().map(|(n, a)| (m.clone(), n, a)));
                }
                self.semi()?;
                D::Import(v)
            }
            "if" => {
                let (mut arms, mut last) = (Vec::new(), None);
                loop {
                    self.need("if")?;
                    self.need("(")?;
                    let c = self.comma()?;
                    self.need(")")?;
                    arms.push((c, self.block()?));
                    if self.ate("else") {
                        if self.is("if") {
                            continue;
                        }
                        last = Some(self.block()?);
                    }
                    break;
                }
                D::If(arms, last)
            }
            "while" => {
                self.p += 1;
                self.need("(")?;
                let c = self.comma()?;
                self.need(")")?;
                D::While(c, self.block()?)
            }
            "do" => {
                self.p += 1;
                let b = self.block()?;
                self.need("while")?;
                self.need("(")?;
                let c = self.comma()?;
                self.need(")")?;
                self.ate(";");
                D::DoWhile(b, c)
            }
            "for" => {
                self.p += 1;
                self.ate("await");
                self.need("(")?;
                let made = matches!(&self.at().k, K::Name(n) if matches!(n.as_str(), "const" | "let" | "var"));
                let at = self.p;
                if made {
                    self.p += 1;
                    let t = self.pattern()?;
                    if self.ate("of") || self.is("in") {
                        let inn = self.ate("in");
                        let l = self.comma()?;
                        self.need(")")?;
                        self.put(out, line, D::Own(names_of(&t)));
                        let l = if inn { call(dot(var("Object"), "keys"), vec![l]) } else { l };
                        let b = self.block()?;
                        match &t {
                            X::Dict(_) => {
                                let n = self.row_name(0);
                                let Body::Many(b) = P::take_apart(vec![(n.clone(), t.clone())], Body::Many(b)) else { unreachable!() };
                                D::For(X::Var(n), l, b)
                            }
                            _ => D::For(t, l, b),
                        }
                    } else {
                        self.p = at;
                        return self.count_loop(out, line);
                    }
                } else {
                    return self.count_loop(out, line);
                }
            }
            "return" => {
                self.p += 1;
                let e = if self.is(";") || self.is("}") || self.at().fresh { None } else { Some(self.comma()?) };
                self.semi()?;
                D::Give(e)
            }
            "break" | "continue" => {
                self.p += 1;
                if matches!(self.at().k, K::Name(_)) && !self.at().fresh {
                    return self.no("a loop with a name");
                }
                self.semi()?;
                if word == "break" { D::Stop } else { D::Skip }
            }
            "throw" => {
                self.p += 1;
                let e = self.comma()?;
                self.semi()?;
                D::Raise(Some(e))
            }
            "try" => {
                self.p += 1;
                let b = self.block()?;
                let (mut catches, mut always) = (Vec::new(), None);
                if self.ate("catch") {
                    let mut n = None;
                    if self.ate("(") {
                        n = Some(self.name()?);
                        if self.ate(":") {
                            self.kind()?;
                        }
                        self.need(")")?;
                    }
                    catches.push((Vec::new(), n, self.block()?));
                }
                if self.ate("finally") {
                    always = Some(self.block()?);
                }
                D::Try(b, catches, always)
            }
            "switch" => {
                self.p += 1;
                self.need("(")?;
                let e = self.comma()?;
                self.need(")")?;
                self.need("{")?;
                let mut arms: Vec<(Vec<X>, Vec<S>)> = Vec::new();
                let mut other = None;
                let mut heads = Vec::new();
                while !self.ate("}") {
                    let is_other = self.ate("default");
                    if !is_other {
                        self.need("case")?;
                        heads.push(self.comma()?);
                    }
                    self.need(":")?;
                    if self.is("case") || self.is("default") {
                        continue;
                    }
                    let mut b = Vec::new();
                    while !self.is("case") && !self.is("default") && !self.is("}") {
                        if self.at().k == K::End {
                            return self.no("a { that never ends");
                        }
                        self.line_into(&mut b);
                    }
                    let ends = matches!(b.last().map(|s| &s.d), Some(D::Stop | D::Give(_) | D::Raise(_) | D::Skip));
                    if !ends && !self.is("}") {
                        return self.no("a `case` that goes on into the next one");
                    }
                    if matches!(b.last().map(|s| &s.d), Some(D::Stop)) {
                        b.pop();
                    }
                    if inner_stop(&b) {
                        return self.no("a `break` deep inside a `case`");
                    }
                    if is_other {
                        other = Some(b);
                        heads.clear();
                    } else {
                        arms.push((std::mem::take(&mut heads), b));
                    }
                }
                D::Pick(e, arms, other)
            }
            _ => {
                let e = self.comma()?;
                let d = self.as_line(e, line)?;
                self.semi()?;
                let up = std::mem::take(&mut self.up);
                out.extend(up);
                self.put(out, line, d);
                return Ok(());
            }
        };
        let up = std::mem::take(&mut self.up);
        out.extend(up);
        self.put(out, line, d);
        Ok(())
    }
    // a value on a line of its own:  x = 5   x++   go()
    fn as_line(&mut self, e: X, line: usize) -> Rr<D> {
        let e = no_before(e);
        Ok(match e {
            X::Put(op, a, b) => match op.as_str() {
                "=" => {
                    // a = b = 5
                    let (mut all, mut v) = (vec![*a], *b);
                    while let X::Put(o, a, b) = v {
                        if o != "=" {
                            return Err((line, "an assignment inside another line".into()));
                        }
                        all.push(*a);
                        v = *b;
                    }
                    if matches!(&all[0], X::Dot(a, n) if n == "exports" && **a == var("module") || matches!(&**a, X::Dot(b, m) if m == "exports" && **b == var("module"))) || matches!(&all[0], X::Dot(a, _) if **a == var("exports")) {
                        return Ok(D::Pass);
                    }
                    match v {
                        X::Fun(i, b) if all.len() == 1 && matches!(all[0], X::Var(_)) => {
                            let X::Var(n) = all.remove(0) else { unreachable!() };
                            D::Fun(made(n, i, *b, line))
                        }
                        v => D::Set(all, v),
                    }
                }
                "??=" | "||=" => D::Set(vec![(*a).clone()], if op == "??=" { X::Bin("??".into(), a, b) } else { X::Or(vec![*a, *b]) }),
                "&&=" => D::Set(vec![(*a).clone()], X::And(vec![*a, *b])),
                _ => D::Op(*a, op.trim_end_matches('=').to_string(), *b),
            },
            // ready && go()
            X::And(mut v) if v.len() == 2 && matches!(v[1], X::Call(..) | X::Put(..)) => {
                let b = v.pop().unwrap();
                let d = self.as_line(b, line)?;
                D::If(vec![(v.pop().unwrap(), vec![S { line, last: line, d }])], None)
            }
            e => D::Do(e),
        })
    }
    fn declare(&mut self, out: &mut Vec<S>, line: usize) -> Rr<()> {
        loop {
            let t = self.pattern()?;
            self.ate("!");
            let k = if self.ate(":") { self.kind()? } else { Kd::Any };
            self.put(out, line, D::Own(names_of(&t)));
            if self.ate("=") {
                let v = self.value()?;
                let up = std::mem::take(&mut self.up);
                out.extend(up);
                let v = match v {
                    // const fs = require("fs")
                    X::Call(f, a) if *f == var("require") && a.len() == 1 => match (&a[0].1, &t) {
                        (X::Str(m), X::Var(n)) => {
                            self.put(out, line, D::Import(vec![(m.clone(), String::new(), n.clone())]));
                            if !self.ate(",") { return Ok(()) } else { continue }
                        }
                        (X::Str(m), X::Dict(d)) => {
                            let v = d.iter().filter_map(|(k, v)| match (k, v) { (X::Str(k), X::Var(v)) => Some((m.clone(), k.clone(), v.clone())), _ => None }).collect();
                            self.put(out, line, D::Import(v));
                            if !self.ate(",") { return Ok(()) } else { continue }
                        }
                        _ => return self.no("this `require`"),
                    },
                    v => v,
                };
                let d = match (t, v) {
                    (X::Var(n), X::Fun(i, b)) => D::Fun(made(n, i, *b, line)),
                    // const { a, b } = person
                    (X::Dict(d), v) => {
                        let from = match &v { X::Var(_) | X::Me | X::Dot(..) => v, _ => return self.no("taking parts out of something that has no name yet") };
                        for (k, t) in d {
                            let X::Str(k) = k else { return self.no("this way of taking parts out") };
                            match t { X::Or(v) => self.put(out, line, D::Set(vec![v[0].clone()], X::Or(vec![dot(from.clone(), &k), v[1].clone()]))), t => self.put(out, line, D::Set(vec![t], dot(from.clone(), &k))) }
                        }
                        if !self.ate(",") { return Ok(()) } else { continue }
                    }
                    (t @ X::Var(_), v) if k != Kd::Any => D::Kind(t, k, Some(v)),
                    (t, v) => match self.as_line(X::Put("=".into(), Box::new(t), Box::new(v)), line)? { d => d },
                };
                self.put(out, line, d);
            } else if k != Kd::Any {
                self.put(out, line, D::Kind(t, k, None));
            }
            if !self.ate(",") {
                return Ok(());
            }
        }
    }
    // a name, [a, b] or { a, b: c }
    fn pattern(&mut self) -> Rr<X> {
        if self.ate("[") {
            let mut v = Vec::new();
            while !self.ate("]") {
                if self.is(",") {
                    v.push(var("_"));
                } else if self.is("...") {
                    return self.no("`...` in a list of names");
                } else {
                    v.push(self.pattern()?);
                }
                if self.is("=") {
                    return self.no("a ready-made value in a list of names");
                }
                self.ate(",");
            }
            return Ok(X::Tuple(v));
        }
        if self.ate("{") {
            let mut v = Vec::new();
            while !self.ate("}") {
                if self.is("...") {
                    return self.no("`...` in a list of names");
                }
                let n = self.name()?;
                let t = if self.ate(":") { self.pattern()? } else { X::Var(n.clone()) };
                // const { page = 1 } = settings
                let t = if self.ate("=") { let r = self.value()?; X::Or(vec![t, r]) } else { t };
                v.push((X::Str(n), t));
                self.ate(",");
            }
            return Ok(X::Dict(v));
        }
        Ok(X::Var(self.name()?))
    }
    // a name for a row that nobody named
    fn row_name(&self, k: usize) -> String {
        let used = |n: &str| self.t.iter().any(|t| t.k == K::Name(n.into()));
        ["row", "one_row", "this_row", "that_row", "each_row"].iter().skip(k).find(|n| !used(n)).unwrap_or(&"its_row").to_string()
    }
    // ([name, score]) => ...   is   (row) => { name = row[0] ... }
    fn take_apart(apart: Vec<(String, X)>, b: Body) -> Body {
        fn parts(at: X, t: &X, out: &mut Vec<(String, X)>) {
            match t {
                X::Var(n) => out.push((n.clone(), at)),
                X::Or(v) => if let X::Var(n) = &v[0] { out.push((n.clone(), X::Or(vec![at, v[1].clone()]))) },
                X::Tuple(v) => v.iter().enumerate().for_each(|(i, t)| parts(X::At(Box::new(at.clone()), Box::new(X::Num(i.to_string(), false))), t, out)),
                X::Dict(d) => d.iter().for_each(|(k, t)| if let X::Str(k) = k { parts(X::Dot(Box::new(at.clone()), k.clone()), t, out) }),
                _ => {}
            }
        }
        if apart.is_empty() {
            return b;
        }
        let mut all = Vec::new();
        apart.iter().for_each(|(n, t)| parts(X::Var(n.clone()), t, &mut all));
        let swap = |x: &X| match x { X::Var(n) => all.iter().find(|a| a.0 == *n).map(|a| a.1.clone()), _ => None };
        match b {
            Body::One(x) => Body::One(swap_x(&x, &swap)),
            Body::Many(b) => {
                let line = b.first().map_or(1, |s| s.line);
                let mut o = vec![S { line, last: line, d: D::Own(all.iter().map(|a| a.0.clone()).collect()) }];
                for (n, t) in &apart {
                    match t {
                        X::Tuple(v) if v.iter().all(|x| matches!(x, X::Var(_))) => o.push(S { line, last: line, d: D::Set(vec![t.clone()], X::Var(n.clone())) }),
                        t => { let mut v = Vec::new(); parts(X::Var(n.clone()), t, &mut v); o.extend(v.into_iter().map(|(n, x)| S { line, last: line, d: D::Set(vec![X::Var(n)], x) })) }
                    }
                }
                o.extend(b);
                Body::Many(o)
            }
        }
    }
    // for (let i = 0; i < n; i++)
    fn count_loop(&mut self, out: &mut Vec<S>, line: usize) -> Rr<()> {
        let mut first = Vec::new();
        if !self.is(";") {
            if matches!(&self.at().k, K::Name(n) if matches!(n.as_str(), "const" | "let" | "var")) {
                self.p += 1;
                self.declare(&mut first, line)?;
            } else {
                let e = self.comma()?;
                let d = self.as_line(e, line)?;
                self.put(&mut first, line, d);
            }
        }
        self.need(";")?;
        let c = if self.is(";") { X::Yes(true) } else { self.comma()? };
        self.need(";")?;
        let mut step = Vec::new();
        while !self.is(")") {
            let e = self.value()?;
            let d = self.as_line(e, line)?;
            self.put(&mut step, line, d);
            self.ate(",");
        }
        self.need(")")?;
        let body = self.block()?;
        // the everyday kind:  one name that goes from here to there in even steps, and that nothing inside changes
        if let ([S { d: D::Own(o), .. }, S { d: D::Set(t, from), .. }], [S { d: D::Op(s, op, by), .. }], X::Cmp(v, ops)) = (&first[..], &step[..], &c) {
            if o.len() == 1 && t.len() == 1 && t[0] == var(&o[0]) && *s == t[0] && v.len() == 2 && v[0] == t[0] && matches!(by, X::Num(..)) && !changes(&body, &o[0]) && !hears(&v[1], &body) {
                let down = op == "-";
                if op == "+" && matches!(ops[0].as_str(), "<" | "<=") || down && matches!(ops[0].as_str(), ">" | ">=") {
                    let X::Num(by, _) = by else { unreachable!() };
                    self.put(out, line, D::Own(o.clone()));
                    let mut a = vec![from.clone(), v[1].clone(), X::Num(if down { format!("-{}", by) } else { by.clone() }, false)];
                    if matches!(ops[0].as_str(), "<=" | ">=") {
                        a.push(X::Yes(true)); // the last one too
                    }
                    self.put(out, line, D::For(t[0].clone(), call(var("range"), a), body));
                    return Ok(());
                }
            }
        }
        let mut b = with_step(body, &step);
        b.extend(step);
        out.extend(first);
        self.put(out, line, D::While(c, b));
        Ok(())
    }
    fn function(&mut self, name: String, line: usize) -> Rr<F> {
        self.skip_angles();
        self.need("(")?;
        let inputs = self.inputs()?;
        let apart = std::mem::take(&mut self.apart);
        let gives = if self.ate(":") { self.kind()? } else { Kd::Any };
        if !self.is("{") {
            return self.no("a function with nothing in it");
        }
        let Body::Many(body) = P::take_apart(apart, Body::Many(self.block()?)) else { unreachable!() };
        Ok(F { name, inputs, gives, body, said: None, marks: vec![], line })
    }
    fn inputs(&mut self) -> Rr<Vec<Par>> {
        let mut v = Vec::new();
        while !self.ate(")") {
            let mut mine = false;
            while matches!(&self.at().k, K::Name(n) if matches!(n.as_str(), "private" | "public" | "protected" | "readonly")) && matches!(self.t[self.p + 1].k, K::Name(_)) {
                self.p += 1;
                mine = true;
            }
            let rest = self.ate("...") as u8;
            if self.is("{") || self.is("[") {
                let t = self.pattern()?;
                let n = self.row_name(self.apart.len());
                if self.ate(":") {
                    self.kind()?;
                }
                if self.is("=") {
                    return self.no("an input that is taken apart, with a ready-made value");
                }
                self.apart.push((n.clone(), t));
                v.push(Par { name: n, kind: Kd::Any, ready: None, rest });
                if !self.is(")") {
                    self.need(",")?;
                }
                continue;
            }
            let name = self.name()?;
            let maybe = self.ate("?");
            let kind = if self.ate(":") { self.kind()? } else { Kd::Any };
            let kind = if maybe && kind != Kd::Any { Kd::Maybe(Box::new(kind)) } else { kind };
            let ready = if self.ate("=") { Some(self.value()?) } else { None };
            v.push(Par { name: if mine { format!("{}\u{1}", name) } else { name }, kind, ready, rest });
            if !self.is(")") {
                self.need(",")?;
            }
        }
        Ok(v)
    }
    fn class(&mut self, line: usize) -> Rr<D> {
        let name = self.name()?;
        self.skip_angles();
        let mut on = Vec::new();
        if self.ate("extends") {
            on.push(self.after()?);
            self.skip_angles();
        }
        if self.ate("implements") {
            while !self.is("{") {
                self.p += 1;
            }
        }
        self.need("{")?;
        let mut body = Vec::new();
        while !self.ate("}") {
            if self.ate(";") {
                continue;
            }
            let from = self.at().line;
            let at = self.p;
            match self.member() {
                Ok(d) => self.put(&mut body, from, d),
                Err((_, why)) => {
                    self.p = at;
                    self.drop_line();
                    if self.p == at {
                        self.p += 1;
                    }
                    self.put(&mut body, from, D::Bad(why));
                }
            }
        }
        Ok(D::Class(Cl { name, on, body, said: None, marks: vec![], line }))
    }
    fn member(&mut self) -> Rr<D> {
        let line = self.at().line;
        let mut marks = Vec::new();
        loop {
            let more = matches!(self.t[self.p + 1].k, K::Name(_) | K::Str(_)) || self.is_at(1, "[") || self.is_at(1, "*");
            match &self.at().k {
                K::Name(n) if more && matches!(n.as_str(), "static" | "async" | "public" | "private" | "protected" | "readonly" | "abstract" | "get" | "set" | "override") => {
                    marks.push(var(match n.as_str() { "static" => "staticmethod", "get" => "property", "set" => "setter", "abstract" => "abstractmethod", _ => "" }));
                    self.p += 1;
                }
                _ => break,
            }
        }
        if self.ate("*") {
            marks.push(var("star"));
        }
        let name = self.name()?;
        let name = match name.as_str() { "constructor" => "__init__".into(), "toString" => "__str__".into(), _ => name };
        self.ate("?");
        self.ate("!");
        if self.is("(") || self.is("<") {
            if marks.contains(&var("abstractmethod")) {
                self.skip_angles();
                self.need("(")?;
                let inputs = self.inputs()?;
                let gives = if self.ate(":") { self.kind()? } else { Kd::Any };
                self.semi()?;
                return Ok(D::Fun(F { name, inputs, gives, body: vec![S { line, last: line, d: D::Pass }], said: None, marks, line }));
            }
            let mut f = self.function(name, line)?;
            f.marks = marks;
            return Ok(D::Fun(f));
        }
        let k = if self.ate(":") { self.kind()? } else { Kd::Any };
        let v = if self.ate("=") { Some(self.value()?) } else { None };
        self.semi()?;
        let d = match v {
            // handle = () => { ... }
            Some(X::Fun(i, b)) => {
                let mut f = made(name, i, *b, line);
                f.marks = marks;
                return Ok(D::Fun(f));
            }
            v => D::Kind(X::Var(name), k, v),
        };
        Ok(if marks.contains(&var("staticmethod")) { D::Static(Box::new(d)) } else { d })
    }
    // <T, U>  after a name
    fn skip_angles(&mut self) {
        if !self.is("<") {
            return;
        }
        let at = self.p;
        let mut deep = 0i32;
        while self.p < self.t.len() - 1 {
            match &self.t[self.p].k {
                K::Op(o) => match o.as_str() {
                    "<" => deep += 1,
                    ">" => deep -= 1,
                    ">>" => deep -= 2,
                    ">>>" => deep -= 3,
                    "," | "[" | "]" | "|" | "{" | "}" | ":" | ";" | "." | "=" | "&" => {}
                    _ => break,
                },
                K::Name(_) | K::Str(_) => {}
                _ => break,
            }
            self.p += 1;
            if deep <= 0 {
                return;
            }
        }
        self.p = at;
    }
    fn shape(&mut self) -> Rr<Vec<(String, Kd)>> {
        self.need("{")?;
        let mut v = Vec::new();
        while !self.ate("}") {
            while self.is("readonly") && matches!(self.t[self.p + 1].k, K::Name(_)) {
                self.p += 1;
            }
            let n = match self.at().k.clone() { K::Str(s) => { self.p += 1; s } _ if self.is("[") => return self.no("an interface with any keys"), _ => self.name()? };
            let maybe = self.ate("?");
            if self.is("(") {
                return self.no("an interface with functions in it");
            }
            self.need(":")?;
            let k = self.kind()?;
            v.push((n, if maybe { Kd::Maybe(Box::new(k)) } else { k }));
            if !self.ate(";") {
                self.ate(",");
            }
        }
        Ok(v)
    }
    fn kind(&mut self) -> Rr<Kd> {
        self.ate("|");
        let mut v = vec![self.one_kind()?];
        while self.ate("|") || self.ate("&") {
            v.push(self.one_kind()?);
        }
        let had = v.len();
        v.retain(|k| *k != Kd::Is(T::Nil));
        let none = v.len() < had;
        v.dedup();
        let k = if v.len() == 1 { v.pop().unwrap() } else if v.is_empty() { Kd::Is(T::Nil) } else { Kd::Any };
        Ok(if none && k != Kd::Is(T::Nil) { Kd::Maybe(Box::new(k)) } else { k })
    }
    fn one_kind(&mut self) -> Rr<Kd> {
        let t = self.at().k.clone();
        let mut k = match t {
            K::Str(_) => {
                self.p += 1;
                Kd::Is(T::Text)
            }
            K::Num(_) => {
                self.p += 1;
                Kd::Is(T::Real)
            }
            K::Op(o) if o == "{" => {
                if self.is_at(1, "[") {
                    // { [name: string]: number }
                    self.p += 2;
                    self.name()?;
                    self.need(":")?;
                    let a = self.kind()?;
                    self.need("]")?;
                    self.need(":")?;
                    let b = self.kind()?;
                    self.ate(";");
                    self.need("}")?;
                    Kd::Dict(Box::new(a), Box::new(b))
                } else {
                    self.shape()?;
                    Kd::Any
                }
            }
            K::Op(o) if o == "[" => {
                self.p += 1;
                let mut v = Vec::new();
                while !self.ate("]") {
                    if matches!(self.at().k, K::Name(_)) && self.is_at(1, ":") {
                        self.p += 2;
                    }
                    v.push(self.kind()?);
                    self.ate(",");
                }
                Kd::Tup(v)
            }
            K::Op(o) if o == "(" => {
                // (a: string) => void   or   (string | number)
                let mut deep = 0;
                let at = self.p;
                loop {
                    deep += self.is("(") as i32 - self.is(")") as i32;
                    self.p += 1;
                    if deep == 0 || self.at().k == K::End {
                        break;
                    }
                }
                if self.ate("=>") {
                    self.kind()?;
                    Kd::Any
                } else {
                    self.p = at + 1;
                    let k = self.kind()?;
                    self.need(")")?;
                    k
                }
            }
            K::Name(n) => {
                self.p += 1;
                if matches!(n.as_str(), "readonly" | "keyof" | "typeof" | "unique") && matches!(self.at().k, K::Name(_)) {
                    return self.one_kind();
                }
                let mut inn = Vec::new();
                while self.ate(".") {
                    self.name()?;
                }
                if self.ate("<") {
                    loop {
                        inn.push(self.kind()?);
                        if self.is(">>") {
                            // two ends in one sign
                            let p = self.p;
                            self.t[p].k = K::Op(">".into());
                            break;
                        }
                        if self.ate(">") {
                            break;
                        }
                        self.need(",")?;
                    }
                }
                let one = |k: usize| Box::new(inn.get(k).cloned().unwrap_or(Kd::Any));
                match n.as_str() {
                    "number" | "bigint" => Kd::Is(T::Real),
                    "string" => Kd::Is(T::Text),
                    "boolean" | "true" | "false" => Kd::Is(T::Bool),
                    "null" | "undefined" | "void" => Kd::Is(T::Nil),
                    "any" | "unknown" | "object" | "never" => Kd::Any,
                    "Array" | "ReadonlyArray" | "Iterable" => Kd::List(one(0)),
                    "Set" => Kd::Set(one(0)),
                    "Map" | "Record" => Kd::Dict(one(0), one(1)),
                    "Promise" | "Readonly" | "Partial" | "Required" => *one(0),
                    _ => Kd::Named(n),
                }
            }
            _ => return self.no(format!("I didn't expect {} in a type", self.show())),
        };
        while self.is("[") && self.is_at(1, "]") && !self.at().fresh {
            self.p += 2;
            k = Kd::List(Box::new(k));
        }
        Ok(k)
    }
    fn comma(&mut self) -> Rr<X> {
        let a = self.value()?;
        if self.is(",") && !self.up.is_empty() {
            return self.no("two things joined with a comma");
        }
        Ok(a)
    }
    // is this  (a, b) =>   ?
    fn arrow_ahead(&self) -> bool {
        let mut k = self.p + self.is("async") as usize;
        if matches!(self.t[k].k, K::Name(_)) {
            return self.t.get(k + 1).map_or(false, |t| t.k == K::Op("=>".into()));
        }
        if self.t[k].k != K::Op("(".into()) {
            return false;
        }
        let mut deep = 0;
        while k < self.t.len() - 1 {
            if let K::Op(o) = &self.t[k].k {
                match o.as_str() {
                    "(" | "[" | "{" => deep += 1,
                    ")" | "]" | "}" => deep -= 1,
                    _ => {}
                }
            }
            k += 1;
            if deep == 0 {
                break;
            }
        }
        match &self.t[k].k {
            K::Op(o) if o == "=>" => true,
            // (a: number): string =>
            K::Op(o) if o == ":" => {
                let mut p = P { t: self.t.clone(), p: k + 1, up: vec![], apart: vec![] };
                p.kind().is_ok() && p.is("=>")
            }
            _ => false,
        }
    }
    fn value(&mut self) -> Rr<X> {
        if self.arrow_ahead() {
            self.ate("async");
            let i = if self.ate("(") { self.inputs()? } else { vec![Par { name: self.name()?, kind: Kd::Any, ready: None, rest: 0 }] };
            let apart = std::mem::take(&mut self.apart);
            if self.ate(":") {
                self.kind()?;
            }
            self.need("=>")?;
            let b = if self.is("{") {
                Body::Many(self.block()?)
            } else {
                let line = self.at().line;
                let e = self.value()?;
                if matches!(e, X::Put(..)) {
                    let d = self.as_line(e, line)?;
                    Body::Many(vec![S { line, last: line, d }])
                } else {
                    Body::One(e)
                }
            };
            return Ok(X::Fun(i, Box::new(P::take_apart(apart, b))));
        }
        let a = self.level(0)?;
        if self.ate("?") {
            let b = self.value()?;
            self.need(":")?;
            let c = self.value()?;
            return Ok(X::If(Box::new(a), Box::new(b), Box::new(c)));
        }
        if let K::Op(o) = &self.at().k {
            let o = o.clone();
            if matches!(o.as_str(), "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "**=" | "??=" | "||=" | "&&=" | "&=" | "|=" | "^=" | "<<=" | ">>=") {
                self.p += 1;
                let b = self.value()?;
                // [a, b] = [b, a]
                let a = match a { X::List(v) => X::Tuple(v), a => a };
                return Ok(X::Put(o, Box::new(a), Box::new(b)));
            }
        }
        Ok(a)
    }
    fn level(&mut self, n: usize) -> Rr<X> {
        const L: &[&[&str]] = &[&["??"], &["||"], &["&&"], &["|"], &["^"], &["&"], &["===", "!==", "==", "!="], &["<=", ">=", "<", ">", "instanceof", "in"], &["<<", ">>", ">>>"], &["+", "-"], &["*", "/", "%"]];
        if n == L.len() {
            return self.sign();
        }
        let mut a = self.level(n + 1)?;
        loop {
            if n == 7 && self.is("as") && !self.at().fresh {
                self.p += 1;
                if !self.ate("const") {
                    self.kind()?;
                }
                continue;
            }
            let Some(o) = L[n].iter().find(|o| self.is(o)) else { return Ok(a) };
            self.p += 1;
            let b = self.level(n + 1)?;
            a = match *o {
                "||" => match a { X::Or(mut v) => { v.push(b); X::Or(v) } a => X::Or(vec![a, b]) },
                "&&" => match a { X::And(mut v) => { v.push(b); X::And(v) } a => X::And(vec![a, b]) },
                "===" | "==" => X::Cmp(vec![a, b], vec!["==".into()]),
                "!==" | "!=" => X::Cmp(vec![a, b], vec!["!=".into()]),
                "<" | ">" | "<=" | ">=" => X::Cmp(vec![a, b], vec![o.to_string()]),
                "in" => X::Cmp(vec![a, b], vec!["in".into()]),
                _ => X::Bin(o.to_string(), Box::new(a), Box::new(b)),
            };
        }
    }
    fn sign(&mut self) -> Rr<X> {
        for o in ["-", "+", "~", "!"] {
            if self.ate(o) {
                let v = self.sign()?;
                return Ok(match (o, v) {
                    ("-", X::Num(n, d)) if !n.starts_with('-') => X::Num(format!("-{}", n), d),
                    ("+", v) => call(var("Number"), vec![v]),
                    ("!", v) => X::Un("not", Box::new(v)),
                    ("-", v) => X::Un("-", Box::new(v)),
                    (_, v) => X::Un("~", Box::new(v)),
                });
            }
        }
        for o in ["++", "--"] {
            if self.ate(o) {
                let v = self.after()?;
                return Ok(X::Put(format!("before{}=", &o[..1]), Box::new(v), Box::new(X::Num("1".into(), false))));
            }
        }
        if self.ate("typeof") {
            let v = self.sign()?;
            return Ok(call(var("typeof"), vec![v]));
        }
        if self.is("delete") && matches!(self.t[self.p + 1].k, K::Name(_)) {
            self.p += 1;
            let v = self.after()?;
            return Ok(call(var("delete"), vec![v]));
        }
        if self.is("void") {
            return self.no("`void`");
        }
        self.ate("await");
        let mut a = self.after()?;
        for o in ["++", "--"] {
            if self.is(o) && !self.at().fresh {
                self.p += 1;
                a = X::Put(format!("{}=", &o[..1]), Box::new(a), Box::new(X::Num("1".into(), false)));
            }
        }
        if self.ate("**") {
            let b = self.sign()?;
            return Ok(X::Bin("**".into(), Box::new(a), Box::new(b)));
        }
        Ok(a)
    }
    fn args(&mut self) -> Rr<Vec<(Option<String>, X)>> {
        let mut v = Vec::new();
        while !self.ate(")") {
            if self.ate("...") {
                v.push((None, X::Spread(Box::new(self.value()?))));
            } else {
                v.push((None, self.value()?));
            }
            if !self.is(")") {
                self.need(",")?;
            }
        }
        Ok(v)
    }
    fn after(&mut self) -> Rr<X> {
        let mut a = if self.is("new") && matches!(self.t[self.p + 1].k, K::Name(_)) {
            self.p += 1;
            let mut f = X::Var(self.name()?);
            while self.ate(".") {
                f = X::Dot(Box::new(f), self.name()?);
            }
            self.skip_angles();
            let v = if self.ate("(") { self.args()? } else { vec![] };
            X::New(Box::new(f), v)
        } else {
            self.atom()?
        };
        loop {
            if self.is("<") {
                // go<number>(5)
                let at = self.p;
                self.skip_angles();
                if !self.is("(") {
                    self.p = at;
                    return Ok(a);
                }
            }
            if self.ate(".") {
                a = X::Dot(Box::new(a), self.name()?);
            } else if self.is("?.") {
                return self.no("`?.`");
            } else if self.is("!") && !self.at().fresh && !self.is_at(1, "=") {
                self.p += 1; // surely there, in TypeScript
            } else if self.is("(") && !self.at().fresh {
                self.p += 1;
                a = X::Call(Box::new(a), self.args()?);
            } else if self.is("[") && !self.at().fresh {
                self.p += 1;
                let i = self.comma()?;
                self.need("]")?;
                a = X::At(Box::new(a), Box::new(i));
            } else {
                return Ok(a);
            }
        }
    }
    fn atom(&mut self) -> Rr<X> {
        let t = self.at().clone();
        self.p += 1;
        match t.k {
            K::Num(n) => {
                let low = n.to_lowercase().trim_end_matches('n').to_string();
                if low.starts_with("0x") || low.starts_with("0b") {
                    return Ok(X::Num(low, false));
                }
                if let Some(o) = low.strip_prefix("0o") {
                    return Ok(X::Num(u64::from_str_radix(o, 8).unwrap_or(0).to_string(), false));
                }
                let d = low.contains(['.', 'e']);
                Ok(X::Num(if low.ends_with('.') { format!("{}0", low) } else if low.starts_with('.') { format!("0{}", low) } else { low }, d))
            }
            K::Str(s) => Ok(X::Str(s)),
            K::Fmt(b) => Ok(X::Fmt(b)),
            K::Rx(a, b) => Ok(X::Rx(a, b)),
            K::Name(n) => match n.as_str() {
                "true" => Ok(X::Yes(true)),
                "false" => Ok(X::Yes(false)),
                "null" | "undefined" => Ok(X::None),
                "this" => Ok(X::Me),
                "super" => {
                    if self.is("(") {
                        return Ok(dot(call(var("super"), vec![]), "__init__"));
                    }
                    Ok(call(var("super"), vec![]))
                }
                "function" => {
                    self.ate("*");
                    if matches!(self.at().k, K::Name(_)) {
                        self.p += 1;
                    }
                    let f = self.function(String::new(), t.line)?;
                    Ok(X::Fun(f.inputs, Box::new(Body::Many(f.body))))
                }
                "async" if self.is("function") => self.atom(),
                "if" | "else" | "for" | "return" | "class" | "while" | "import" | "yield" | "new" | "case" | "const" | "let" | "var" => {
                    self.p -= 1;
                    self.no(format!("I didn't expect {} here", n))
                }
                _ => Ok(X::Var(n)),
            },
            K::Op(o) if o == "(" => {
                let e = self.value()?;
                if self.is(",") {
                    return self.no("two things joined with a comma");
                }
                self.need(")")?;
                Ok(e)
            }
            K::Op(o) if o == "[" => {
                let mut v = Vec::new();
                while !self.ate("]") {
                    let star = self.ate("...");
                    let e = self.value()?;
                    v.push(if star { X::Spread(Box::new(e)) } else { e });
                    if !self.is("]") {
                        self.need(",")?;
                    }
                }
                Ok(X::List(v))
            }
            K::Op(o) if o == "{" => {
                let mut v = Vec::new();
                while !self.ate("}") {
                    if self.ate("...") {
                        v.push((X::Spread(Box::new(self.value()?)), X::None));
                    } else {
                        let k = match self.at().k.clone() {
                            K::Str(s) => X::Str(s),
                            K::Num(n) => X::Str(n),
                            K::Name(n) => X::Str(n),
                            K::Op(o) if o == "[" => {
                                self.p += 1;
                                let e = self.value()?;
                                if !self.is("]") {
                                    return self.no("I expected ]");
                                }
                                e
                            }
                            _ => return self.no(format!("I didn't expect {} here", self.show())),
                        };
                        self.p += 1;
                        if self.is("(") {
                            return self.no("a function inside { }");
                        }
                        if self.ate(":") {
                            v.push((k, self.value()?));
                        } else {
                            let X::Str(n) = &k else { return self.no("I expected :") };
                            let n = n.clone();
                            v.push((k, X::Var(n)));
                        }
                    }
                    if !self.is("}") {
                        self.need(",")?;
                    }
                }
                Ok(X::Dict(v))
            }
            _ => {
                self.p -= 1;
                self.no(format!("I didn't expect {} here", self.show()))
            }
        }
    }
}

fn made(name: String, inputs: Vec<Par>, b: Body, line: usize) -> F {
    let body = match b { Body::Many(b) => b, Body::One(e) => vec![S { line, last: line, d: D::Give(Some(e)) }] };
    F { name, inputs, gives: Kd::Any, body, said: None, marks: vec![], line }
}
fn names_of(t: &X) -> Vec<String> {
    match t {
        X::Var(n) => vec![n.clone()],
        X::Tuple(v) => v.iter().flat_map(names_of).collect(),
        X::Dict(d) => d.iter().flat_map(|p| names_of(&p.1)).collect(),
        X::Or(v) => names_of(&v[0]),
        _ => vec![],
    }
}
// a `break` for the switch, hidden in an if
fn inner_stop(b: &[S]) -> bool {
    b.iter().any(|s| match &s.d {
        D::Stop => true,
        D::If(a, e) => a.iter().any(|x| inner_stop(&x.1)) || e.as_ref().map_or(false, |x| inner_stop(x)),
        D::Try(a, c, e) => inner_stop(a) || c.iter().any(|x| inner_stop(&x.2)) || e.as_ref().map_or(false, |x| inner_stop(x)),
        _ => false,
    })
}
// `continue` still has to do the  i++  of its loop
fn with_step(b: Vec<S>, step: &[S]) -> Vec<S> {
    let mut out = Vec::new();
    for mut s in b {
        match &mut s.d {
            D::Skip => out.extend(step.iter().cloned()),
            D::If(a, e) => {
                a.iter_mut().for_each(|x| x.1 = with_step(std::mem::take(&mut x.1), step));
                if let Some(x) = e { *x = with_step(std::mem::take(x), step); }
            }
            D::Try(a, c, _) => {
                *a = with_step(std::mem::take(a), step);
                c.iter_mut().for_each(|x| x.2 = with_step(std::mem::take(&mut x.2), step));
            }
            D::Pick(_, a, e) => {
                a.iter_mut().for_each(|x| x.1 = with_step(std::mem::take(&mut x.1), step));
                if let Some(x) = e { *x = with_step(std::mem::take(x), step); }
            }
            _ => {}
        }
        out.push(s);
    }
    out
}
// does the loop change what it counts up to?
fn hears(to: &X, body: &[S]) -> bool {
    let mut names = Vec::new();
    let mut calls = false;
    look_x(to, &mut |x| match x {
        X::Var(n) => names.push(n.clone()),
        X::Dot(a, _) if **a == X::Me => calls = true,
        _ => {}
    });
    names.iter().any(|n| changes(body, n)) || calls && any_x(body, &mut |x| matches!(x, X::Call(f, _) if matches!(&**f, X::Dot(_, n) if matches!(n.as_str(), "push" | "pop" | "shift" | "splice" | "unshift"))))
}

// ++i  on a line of its own is the same as  i++
fn no_before(e: X) -> X {
    match e { X::Put(o, a, b) if o.starts_with("before") => X::Put(o["before".len()..].into(), a, b), e => e }
}
// const note = { id: nextId++, title }   is two steps in Lakerek:  the line, and then  nextId += 1
fn two_steps(b: Vec<S>) -> Vec<S> {
    let mut out = Vec::new();
    for mut s in b {
        match &mut s.d {
            D::If(a, e) => { a.iter_mut().for_each(|x| x.1 = two_steps(std::mem::take(&mut x.1))); if let Some(e) = e { *e = two_steps(std::mem::take(e)) } }
            D::While(_, b) | D::DoWhile(b, _) | D::For(_, _, b) | D::With(_, _, b) => *b = two_steps(std::mem::take(b)),
            D::Pick(_, a, e) => { a.iter_mut().for_each(|x| x.1 = two_steps(std::mem::take(&mut x.1))); if let Some(e) = e { *e = two_steps(std::mem::take(e)) } }
            D::Try(a, c, e) => { *a = two_steps(std::mem::take(a)); c.iter_mut().for_each(|x| x.2 = two_steps(std::mem::take(&mut x.2))); if let Some(e) = e { *e = two_steps(std::mem::take(e)) } }
            D::Fun(f) => f.body = two_steps(std::mem::take(&mut f.body)),
            D::Class(c) => c.body = two_steps(std::mem::take(&mut c.body)),
            D::Do(X::Call(_, a)) => for x in a.iter_mut() { if let X::Fun(_, b) = &mut x.1 { if let Body::Many(b) = &mut **b { *b = two_steps(std::mem::take(b)) } } }
            _ => {}
        }
        let (D::Set(_, x) | D::Kind(_, _, Some(x)) | D::Do(x)) = &s.d else { out.push(s); continue };
        let mut all: Vec<X> = Vec::new();
        let mut odd = false;
        look_x(x, &mut |x| match x { X::Put(..) => all.push(x.clone()), X::Fun(..) | X::Each(..) | X::And(_) | X::Or(_) | X::If(..) => odd = true, X::Call(f, _) if matches!(&**f, X::Var(_)) => odd = true, _ => {} });
        let [put @ X::Put(o, a, n)] = &all[..] else { out.push(s); continue };
        let mut uses = 0;
        look_x(x, &mut |x| if x == &**a { uses += 1 });
        let before = o.starts_with("before");
        if odd || uses != 1 || !matches!(o.trim_start_matches("before"), "+=" | "-=") || !(before || **n == X::Num("1".into(), false)) || !matches!(&**a, X::Var(_) | X::Dot(..)) || x == put { out.push(s); continue }
        let step = S { line: s.line, last: s.line, d: D::Op((**a).clone(), o.trim_start_matches("before").trim_end_matches('=').into(), (**n).clone()) };
        let line = swap_all(&[s], &|x| if x == put { Some((**a).clone()) } else { None }).remove(0);
        if before { out.push(step); out.push(line) } else { out.push(line); out.push(step) }
    }
    out
}
