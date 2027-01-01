// Reads a Python program for  lakerek convert shop.py  : words first, then the tree that convert.rs writes as Lakerek
use crate::convert::*;

#[derive(Clone, Debug, PartialEq)]
enum K {
    Name(String),
    Num(String),
    Str(String),
    Fmt(Vec<Bit>),
    Op(String),
    Line,
    In,
    Out,
    End,
}
#[derive(Clone, Debug)]
struct Tk {
    k: K,
    line: usize,
}

const OPS: &[&str] = &["**=", "//=", ">>=", "<<=", "...", "**", "//", "==", "!=", "<=", ">=", "->", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", ":=", "<<", ">>", "+", "-", "*", "/", "%", "(", ")", "[", "]", "{", "}", ",", ":", ".", ";", "@", "=", "<", ">", "&", "|", "^", "~"];

// the letters after a \ in text
fn escape(c: &[char], i: &mut usize, out: &mut String) {
    *i += 1;
    let Some(&n) = c.get(*i) else { return };
    *i += 1;
    let mut hex = |k: usize, i: &mut usize| {
        let t: String = c[*i..(*i + k).min(c.len())].iter().collect();
        if let Some(x) = u32::from_str_radix(&t, 16).ok().and_then(char::from_u32) {
            out.push(x);
            *i += k;
        }
    };
    match n {
        'n' => out.push('\n'),
        't' => out.push('\t'),
        'r' => out.push('\r'),
        '0' => out.push('\0'),
        'a' => out.push('\x07'),
        'x' => hex(2, i),
        'u' => hex(4, i),
        'U' => hex(8, i),
        '\n' => {}
        '\\' | '\'' | '"' => out.push(n),
        _ => {
            out.push('\\');
            out.push(n);
        }
    }
}

fn words(src: &str, notes: &mut Notes) -> Result<Vec<Tk>, (usize, String)> {
    let c: Vec<char> = src.chars().collect();
    let mut out: Vec<Tk> = Vec::new();
    let (mut i, mut line, mut deep) = (0, 1, 0usize);
    let mut ins = vec![0usize];
    let mut fresh = true;
    while i < c.len() {
        if fresh && deep == 0 {
            let mut w = 0;
            while i < c.len() && matches!(c[i], ' ' | '\t' | '\x0c') {
                w += if c[i] == '\t' { 8 - w % 8 } else { 1 };
                i += 1;
            }
            if i >= c.len() {
                break;
            }
            fresh = false;
            if c[i] != '#' && c[i] != '\n' {
                if w > *ins.last().unwrap() {
                    ins.push(w);
                    out.push(Tk { k: K::In, line });
                }
                while w < *ins.last().unwrap() {
                    ins.pop();
                    out.push(Tk { k: K::Out, line });
                }
            }
        }
        let ch = c[i];
        if ch == '\n' {
            if deep == 0 && !matches!(out.last().map(|t| &t.k), None | Some(K::Line | K::In | K::Out)) {
                out.push(Tk { k: K::Line, line });
            }
            line += 1;
            i += 1;
            fresh = true;
            continue;
        }
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch == '\\' && c.get(i + 1) == Some(&'\n') {
            i += 2;
            line += 1;
            continue;
        }
        if ch == '#' {
            let from = i;
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            let t: String = c[from + 1..i].iter().collect();
            notes.add(line, t.trim(), out.last().map_or(false, |t| t.line == line && !matches!(t.k, K::Line | K::In | K::Out)));
            continue;
        }
        // text, with the letters in front of it:  f"..."  r"..."  b"..."
        let mut p = i;
        while p < c.len() && p - i < 2 && matches!(c[p], 'f' | 'F' | 'r' | 'R' | 'b' | 'B' | 'u' | 'U') {
            p += 1;
        }
        if p < c.len() && matches!(c[p], '"' | '\'') {
            let front: String = c[i..p].iter().collect::<String>().to_lowercase();
            let q = c[p];
            let three = c.get(p + 1) == Some(&q) && c.get(p + 2) == Some(&q);
            let n = if three { 3 } else { 1 };
            let from = line;
            i = p + n;
            let start = i;
            loop {
                match c.get(i) {
                    None => return Err((from, "a text that never ends".into())),
                    Some('\\') => {
                        if c.get(i + 1) == Some(&'\n') {
                            line += 1;
                        }
                        i += 2;
                    }
                    Some('\n') if !three => return Err((from, "a text that never ends".into())),
                    Some(&x) if x == q && (!three || c.get(i + 1) == Some(&q) && c.get(i + 2) == Some(&q)) => break,
                    Some(&x) => {
                        if x == '\n' {
                            line += 1;
                        }
                        i += 1;
                    }
                }
            }
            let inside = &c[start..i];
            i += n;
            if front.contains('b') {
                return Err((from, "bytes, like b\"...\"".into()));
            }
            let raw = front.contains('r');
            let k = if front.contains('f') { K::Fmt(f_text(inside, raw, from)?) } else { K::Str(plain(inside, raw)) };
            // "a" "b"  is one text
            match (out.last_mut().map(|t| &mut t.k), &k) {
                (Some(K::Str(a)), K::Str(b)) => a.push_str(b),
                (Some(K::Fmt(a)), K::Fmt(b)) => a.extend(b.clone()),
                (Some(K::Fmt(a)), K::Str(b)) => a.push(Bit::Say(b.clone())),
                (Some(x @ K::Str(_)), K::Fmt(b)) => {
                    let K::Str(a) = x.clone() else { unreachable!() };
                    let mut v = vec![Bit::Say(a)];
                    v.extend(b.clone());
                    *x = K::Fmt(v);
                }
                _ => out.push(Tk { k, line: from }),
            }
            continue;
        }
        if ch.is_ascii_digit() || ch == '.' && c.get(i + 1).map_or(false, |x| x.is_ascii_digit()) {
            let from = i;
            let odd = ch == '0' && matches!(c.get(i + 1), Some('x' | 'X' | 'b' | 'B' | 'o' | 'O'));
            while i < c.len() && (c[i].is_ascii_alphanumeric() || c[i] == '_' || c[i] == '.' || matches!(c[i], '+' | '-') && !odd && matches!(c[i - 1], 'e' | 'E')) {
                i += 1;
            }
            out.push(Tk { k: K::Num(c[from..i].iter().filter(|x| **x != '_').collect()), line });
            continue;
        }
        if ch.is_alphabetic() || ch == '_' {
            let from = i;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            out.push(Tk { k: K::Name(c[from..i].iter().collect()), line });
            continue;
        }
        let Some(op) = OPS.iter().find(|o| o.chars().enumerate().all(|(k, x)| c.get(i + k) == Some(&x))) else {
            return Err((line, format!("the sign {}", ch)));
        };
        match *op {
            "(" | "[" | "{" => deep += 1,
            ")" | "]" | "}" => deep = deep.saturating_sub(1),
            _ => {}
        }
        i += op.len();
        out.push(Tk { k: K::Op(op.to_string()), line });
    }
    if !matches!(out.last().map(|t| &t.k), None | Some(K::Line)) {
        out.push(Tk { k: K::Line, line });
    }
    while ins.len() > 1 {
        ins.pop();
        out.push(Tk { k: K::Out, line });
    }
    out.push(Tk { k: K::End, line });
    Ok(out)
}
fn plain(c: &[char], raw: bool) -> String {
    let mut s = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '\\' && !raw {
            escape(c, &mut i, &mut s);
        } else {
            s.push(c[i]);
            i += 1;
        }
    }
    s
}
fn f_text(c: &[char], raw: bool, line: usize) -> Result<Vec<Bit>, (usize, String)> {
    let mut out = Vec::new();
    let mut s = String::new();
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '\\' if !raw => escape(c, &mut i, &mut s),
            '{' if c.get(i + 1) == Some(&'{') => {
                s.push('{');
                i += 2;
            }
            '}' => {
                s.push('}');
                i += if c.get(i + 1) == Some(&'}') { 2 } else { 1 };
            }
            '{' => {
                i += 1;
                let from = i;
                let (mut deep, mut q) = (0, None);
                while i < c.len() {
                    match (q, c[i]) {
                        (Some(x), y) if x == y => q = None,
                        (Some(_), _) => {}
                        (None, '\'' | '"') => q = Some(c[i]),
                        (None, '(' | '[' | '{') => deep += 1,
                        (None, '}') if deep == 0 => break,
                        (None, ':') if deep == 0 => break,
                        (None, '!') if deep == 0 && c.get(i + 1) != Some(&'=') => break,
                        (None, ')' | ']' | '}') => deep -= 1,
                        _ => {}
                    }
                    i += 1;
                }
                let mut code: String = c[from..i].iter().collect();
                if !s.is_empty() {
                    out.push(Bit::Say(std::mem::take(&mut s)));
                }
                if code.trim_end().ends_with('=') && !code.trim_end().ends_with("==") {
                    out.push(Bit::Say(code.clone()));
                    code = code.trim_end().trim_end_matches('=').to_string();
                }
                let mut look = String::new();
                if c.get(i) == Some(&'!') {
                    look.push('!');
                    look.push(*c.get(i + 1).unwrap_or(&'s'));
                    i += 2;
                }
                if c.get(i) == Some(&':') {
                    i += 1;
                    let mut deep = 0;
                    while i < c.len() && (c[i] != '}' || deep > 0) {
                        deep += (c[i] == '{') as i32 - (c[i] == '}') as i32;
                        look.push(c[i]);
                        i += 1;
                    }
                }
                i += 1;
                let e = one_value(&code).map_err(|e| (line, e.1))?;
                out.push(Bit::Val(e, look));
            }
            x => {
                s.push(x);
                i += 1;
            }
        }
    }
    if !s.is_empty() || out.is_empty() {
        out.push(Bit::Say(s));
    }
    Ok(out)
}
fn one_value(code: &str) -> Result<X, (usize, String)> {
    let t = words(&format!("({})", code), &mut Notes::default())?;
    let mut p = P { t, p: 0 };
    p.value_list()
}

struct P {
    t: Vec<Tk>,
    p: usize,
}
type Rr<T> = Result<T, (usize, String)>;

pub fn read(src: &str, notes: &mut Notes) -> Rr<Vec<S>> {
    let t = words(src, notes)?;
    let mut p = P { t, p: 0 };
    let mut out = Vec::new();
    while p.t[p.p].k != K::End {
        p.line_into(&mut out);
    }
    Ok(out)
}

impl P {
    fn is(&self, s: &str) -> bool {
        self.is_at(0, s)
    }
    fn is_at(&self, n: usize, s: &str) -> bool {
        match self.t.get(self.p + n).map(|t| &t.k) {
            Some(K::Op(o)) => o == s,
            Some(K::Name(o)) => o == s,
            _ => false,
        }
    }
    fn ate(&mut self, s: &str) -> bool {
        let y = self.is(s);
        self.p += y as usize;
        y
    }
    fn line(&self) -> usize {
        self.t[self.p.min(self.t.len() - 1)].line
    }
    fn no<T>(&self, s: impl Into<String>) -> Rr<T> {
        Err((self.line(), s.into()))
    }
    fn show(&self) -> String {
        match &self.t[self.p].k {
            K::Name(n) | K::Op(n) | K::Num(n) => n.clone(),
            K::Str(_) | K::Fmt(_) => "a text".into(),
            _ => "the end of the line".into(),
        }
    }
    fn need(&mut self, s: &str) -> Rr<()> {
        if self.ate(s) { Ok(()) } else { self.no(format!("I expected {} but found {}", s, self.show())) }
    }
    fn name(&mut self) -> Rr<String> {
        match &self.t[self.p].k {
            K::Name(n) => {
                let n = n.clone();
                self.p += 1;
                Ok(n)
            }
            _ => self.no(format!("I expected a name but found {}", self.show())),
        }
    }
    // the rest of a line I couldn't read, and the block under it
    fn drop_line(&mut self) {
        while !matches!(self.t[self.p].k, K::Line | K::End) {
            self.p += 1;
        }
        self.p += (self.t[self.p].k == K::Line) as usize;
        if self.t[self.p].k == K::In {
            let mut deep = 0;
            loop {
                match self.t[self.p].k {
                    K::In => deep += 1,
                    K::Out => deep -= 1,
                    K::End => return,
                    _ => {}
                }
                self.p += 1;
                if deep == 0 {
                    return;
                }
            }
        }
    }
    fn last(&self) -> usize {
        let mut k = self.p;
        while k > 0 && matches!(self.t[k - 1].k, K::Line | K::In | K::Out) {
            k -= 1;
        }
        if k > 0 { self.t[k - 1].line } else { 1 }
    }
    fn line_into(&mut self, out: &mut Vec<S>) {
        if matches!(self.t[self.p].k, K::Line | K::In | K::Out) {
            self.p += 1;
            return;
        }
        let (from, at) = (self.line(), self.p);
        match self.statement(out) {
            Ok(()) => {}
            Err((_, why)) => {
                self.p = at;
                self.drop_line();
                let last = self.last().max(from);
                out.push(S { line: from, last, d: D::Bad(why) });
            }
        }
    }
    fn block(&mut self) -> Rr<Vec<S>> {
        self.need(":")?;
        let mut out = Vec::new();
        if self.t[self.p].k != K::Line {
            self.simple(&mut out)?;
            return Ok(out);
        }
        self.p += 1;
        if self.t[self.p].k != K::In {
            return self.no("there's nothing in this block");
        }
        self.p += 1;
        while !matches!(self.t[self.p].k, K::Out | K::End) {
            self.line_into(&mut out);
        }
        self.p += (self.t[self.p].k == K::Out) as usize;
        Ok(out)
    }
    // a = 1; b = 2
    fn simple(&mut self, out: &mut Vec<S>) -> Rr<()> {
        loop {
            let line = self.line();
            let d = self.small()?;
            out.push(S { line, last: self.last().max(line), d });
            if self.ate(";") && self.t[self.p].k != K::Line {
                continue;
            }
            break;
        }
        match self.t[self.p].k {
            K::Line => {
                self.p += 1;
                Ok(())
            }
            K::End => Ok(()),
            _ => self.no(format!("I didn't expect {} here", self.show())),
        }
    }
    fn statement(&mut self, out: &mut Vec<S>) -> Rr<()> {
        let line = self.line();
        let word = match &self.t[self.p].k {
            K::Name(n) => n.clone(),
            K::Op(o) if o == "@" => "@".into(),
            _ => String::new(),
        };
        let d = match word.as_str() {
            "if" => {
                self.p += 1;
                let mut arms = vec![(self.value()?, self.block()?)];
                let mut last = None;
                loop {
                    if self.ate("elif") {
                        let c = self.value()?;
                        arms.push((c, self.block()?));
                    } else if self.ate("else") {
                        last = Some(self.block()?);
                        break;
                    } else {
                        break;
                    }
                }
                D::If(arms, last)
            }
            "while" => {
                self.p += 1;
                let c = self.value()?;
                let b = self.block()?;
                if self.is("else") {
                    return self.no("`else` after a loop has no match in Lakerek");
                }
                D::While(c, b)
            }
            "for" => {
                self.p += 1;
                let t = self.targets()?;
                self.need("in")?;
                let i = self.value_list()?;
                let b = self.block()?;
                if self.is("else") {
                    return self.no("`else` after a loop has no match in Lakerek");
                }
                D::For(t, i, b)
            }
            "@" | "def" | "class" => {
                let mut marks = Vec::new();
                while self.ate("@") {
                    marks.push(self.value()?);
                    self.p += (self.t[self.p].k == K::Line) as usize;
                }
                self.ate("async");
                if self.is("def") { self.def(marks)? } else if self.is("class") { self.class(marks)? } else { return self.no("I expected a function or a class") }
            }
            "async" => {
                self.p += 1;
                if !self.is("def") {
                    return self.statement(out);
                }
                self.def(Vec::new())?
            }
            "try" => {
                self.p += 1;
                let body = self.block()?;
                let (mut catches, mut always) = (Vec::new(), None);
                loop {
                    if self.ate("except") {
                        let mut kinds = Vec::new();
                        let mut name = None;
                        if !self.is(":") {
                            match self.value()? {
                                X::Tuple(v) => kinds.extend(v),
                                x => kinds.push(x),
                            }
                            if self.ate("as") {
                                name = Some(self.name()?);
                            }
                        }
                        let kinds = kinds.iter().map(|x| match x { X::Var(n) => n.clone(), X::Dot(_, n) => n.clone(), _ => "?".into() }).collect();
                        catches.push((kinds, name, self.block()?));
                    } else if self.ate("finally") {
                        always = Some(self.block()?);
                    } else if self.is("else") {
                        return self.no("`else` after `try` has no match in Lakerek");
                    } else {
                        break;
                    }
                }
                D::Try(body, catches, always)
            }
            "with" => {
                self.p += 1;
                let e = self.value()?;
                let n = if self.ate("as") { Some(self.targets()?) } else { None };
                if self.is(",") {
                    return self.no("more than one thing after `with`");
                }
                D::With(e, n, self.block()?)
            }
            "match" if !self.is_at(1, "=") && !self.is_at(1, ".") && !self.is_at(1, "(") && !self.is_at(1, ",") => {
                self.p += 1;
                let e = self.value_list()?;
                self.need(":")?;
                self.p += 2;
                let (mut arms, mut other) = (Vec::new(), None);
                while self.ate("case") {
                    if self.is("_") && self.is_at(1, ":") {
                        self.p += 1;
                        other = Some(self.block()?);
                        continue;
                    }
                    let mut v = vec![self.bits(1)?];
                    while self.ate("|") {
                        v.push(self.bits(1)?);
                    }
                    if v.iter().any(|x| !matches!(x, X::Str(_) | X::Num(..) | X::Yes(_) | X::Dot(..) | X::Un(..))) {
                        return self.no("this kind of `case`");
                    }
                    arms.push((v, self.block()?));
                }
                self.p += (self.t[self.p].k == K::Out) as usize;
                D::Pick(e, arms, other)
            }
            _ => return self.simple(out),
        };
        out.push(S { line, last: self.last().max(line), d });
        Ok(())
    }
    fn kind(&mut self) -> Rr<Kd> {
        let e = self.bits(0)?;
        Ok(kind_of(&e))
    }
    fn inputs(&mut self, end: &str, kinds: bool) -> Rr<Vec<Par>> {
        let mut out = Vec::new();
        while !self.is(end) {
            if self.ate("/") || self.is("*") && self.is_at(1, ",") {
                self.ate("*");
                self.ate(",");
                continue;
            }
            let rest = if self.ate("**") { 2 } else if self.ate("*") { 1 } else { 0 };
            let name = self.name()?;
            let kind = if kinds && self.ate(":") { self.kind()? } else { Kd::Any };
            let ready = if self.ate("=") { Some(self.value()?) } else { None };
            out.push(Par { name, kind, ready, rest });
            if !self.ate(",") {
                break;
            }
        }
        self.need(end)?;
        Ok(out)
    }
    fn def(&mut self, marks: Vec<X>) -> Rr<D> {
        self.need("def")?;
        let line = self.line();
        let name = self.name()?;
        self.need("(")?;
        let inputs = self.inputs(")", true)?;
        let gives = if self.ate("->") { self.kind()? } else { Kd::Any };
        let mut body = self.block()?;
        let said = said_first(&mut body);
        Ok(D::Fun(F { name, inputs, gives, body, said, marks, line }))
    }
    fn class(&mut self, marks: Vec<X>) -> Rr<D> {
        self.need("class")?;
        let line = self.line();
        let name = self.name()?;
        let mut on = Vec::new();
        if self.ate("(") {
            while !self.ate(")") {
                if self.is_at(1, "=") {
                    self.p += 2;
                    self.value()?;
                } else {
                    on.push(self.value()?);
                }
                self.ate(",");
            }
        }
        let mut body = self.block()?;
        let said = said_first(&mut body);
        Ok(D::Class(Cl { name, on, body, said, marks, line }))
    }
    fn small(&mut self) -> Rr<D> {
        let word = match &self.t[self.p].k {
            K::Name(n) => n.clone(),
            _ => String::new(),
        };
        let done = |p: &P| matches!(p.t[p.p].k, K::Line | K::End) || p.is(";");
        match word.as_str() {
            "return" => {
                self.p += 1;
                return Ok(D::Give(if done(self) { None } else { Some(self.value_list()?) }));
            }
            "pass" => {
                self.p += 1;
                return Ok(D::Pass);
            }
            "break" => {
                self.p += 1;
                return Ok(D::Stop);
            }
            "continue" => {
                self.p += 1;
                return Ok(D::Skip);
            }
            "raise" => {
                self.p += 1;
                let e = if done(self) { None } else { Some(self.value()?) };
                if self.ate("from") {
                    self.value()?;
                }
                return Ok(D::Raise(e));
            }
            "global" | "nonlocal" => {
                self.p += 1;
                let mut v = vec![self.name()?];
                while self.ate(",") {
                    v.push(self.name()?);
                }
                return if word == "global" { Ok(D::Shared(v)) } else { self.no("`nonlocal`: Lakerek has no functions inside functions") };
            }
            "del" => {
                self.p += 1;
                let mut v = vec![self.value()?];
                while self.ate(",") {
                    v.push(self.value()?);
                }
                return Ok(D::Del(v));
            }
            "assert" => {
                self.p += 1;
                let c = self.value()?;
                let m = if self.ate(",") { Some(self.value()?) } else { None };
                return Ok(D::Must(c, m));
            }
            "import" => {
                self.p += 1;
                let mut v = Vec::new();
                loop {
                    let mut n = self.name()?;
                    while self.ate(".") {
                        n = format!("{}.{}", n, self.name()?);
                    }
                    let a = if self.ate("as") { self.name()? } else { n.clone() };
                    v.push((n, String::new(), a));
                    if !self.ate(",") {
                        break;
                    }
                }
                return Ok(D::Import(v));
            }
            "from" => {
                self.p += 1;
                let mut m = String::new();
                while self.ate(".") {
                    m.push('.');
                }
                while !self.is("import") {
                    m.push_str(&self.name()?);
                    if self.ate(".") {
                        m.push('.');
                    }
                }
                self.need("import")?;
                let open = self.ate("(");
                let mut v = Vec::new();
                if self.ate("*") {
                    v.push((m.clone(), "*".into(), "*".into()));
                } else {
                    while !self.is(")") && !done(self) {
                        let n = self.name()?;
                        let a = if self.ate("as") { self.name()? } else { n.clone() };
                        v.push((m.clone(), n, a));
                        if !self.ate(",") {
                            break;
                        }
                    }
                }
                if open {
                    self.need(")")?;
                }
                return Ok(D::Import(v));
            }
            "yield" => {
                self.p += 1;
                if self.is("from") {
                    return self.no("`yield from`");
                }
                return Ok(D::Yield(self.value_list()?));
            }
            _ => {}
        }
        let first = self.value_list()?;
        if self.ate(":") {
            let k = self.kind()?;
            let v = if self.ate("=") { Some(self.value_list()?) } else { None };
            return Ok(D::Kind(first, k, v));
        }
        for op in ["+=", "-=", "*=", "/=", "//=", "%=", "**=", "&=", "|=", "^=", ">>=", "<<="] {
            if self.ate(op) {
                let v = self.value_list()?;
                return Ok(D::Op(first, op.trim_end_matches('=').to_string(), v));
            }
        }
        if self.is("=") {
            let mut all = vec![first];
            while self.ate("=") {
                all.push(self.value_list()?);
            }
            let v = all.pop().unwrap();
            // square = lambda x: x * x
            if let ([X::Var(n)], X::Fun(i, b)) = (&all[..], &v) {
                let line = self.line();
                let body = match &**b { Body::Many(b) => b.clone(), Body::One(e) => vec![S { line, last: line, d: D::Give(Some(e.clone())) }] };
                return Ok(D::Fun(F { name: n.clone(), inputs: i.clone(), gives: Kd::Any, body, said: None, marks: vec![], line }));
            }
            return Ok(D::Set(all, v));
        }
        Ok(D::Do(first))
    }
    fn targets(&mut self) -> Rr<X> {
        let mut v = Vec::new();
        let mut many = false;
        loop {
            v.push(self.after()?);
            if !self.ate(",") {
                break;
            }
            many = true;
            if self.is("in") || self.is("=") || self.is(":") {
                break;
            }
        }
        Ok(if many { X::Tuple(v) } else { v.pop().unwrap() })
    }
    fn value_list(&mut self) -> Rr<X> {
        let one = |p: &mut P| if p.ate("*") { p.bits(0).map(|x| X::Spread(Box::new(x))) } else { p.value() };
        let first = one(self)?;
        if !self.is(",") {
            return Ok(first);
        }
        let mut v = vec![first];
        while self.ate(",") {
            if matches!(self.t[self.p].k, K::Line | K::End) || self.is("=") || self.is(")") || self.is(":") || self.is(";") {
                break;
            }
            v.push(one(self)?);
        }
        Ok(X::Tuple(v))
    }
    fn value(&mut self) -> Rr<X> {
        if self.ate("lambda") {
            let i = self.inputs(":", false)?;
            let e = self.value()?;
            return Ok(X::Fun(i, Box::new(Body::One(e))));
        }
        if matches!(self.t[self.p].k, K::Name(_)) && self.is_at(1, ":=") {
            return self.no("`:=`");
        }
        if self.is("yield") {
            return self.no("`yield` inside a line");
        }
        let a = self.either()?;
        if self.ate("if") {
            let c = self.either()?;
            self.need("else")?;
            let b = self.value()?;
            return Ok(X::If(Box::new(c), Box::new(a), Box::new(b)));
        }
        Ok(a)
    }
    fn either(&mut self) -> Rr<X> {
        let a = self.both()?;
        if !self.is("or") {
            return Ok(a);
        }
        let mut v = vec![a];
        while self.ate("or") {
            v.push(self.both()?);
        }
        Ok(X::Or(v))
    }
    fn both(&mut self) -> Rr<X> {
        let a = self.not()?;
        if !self.is("and") {
            return Ok(a);
        }
        let mut v = vec![a];
        while self.ate("and") {
            v.push(self.not()?);
        }
        Ok(X::And(v))
    }
    fn not(&mut self) -> Rr<X> {
        if self.ate("not") {
            return Ok(X::Un("not", Box::new(self.not()?)));
        }
        let mut v = vec![self.bits(0)?];
        let mut ops = Vec::new();
        loop {
            let op = if self.is("not") && self.is_at(1, "in") {
                self.p += 2;
                "not in".to_string()
            } else if self.ate("in") {
                "in".into()
            } else if self.ate("is") {
                if self.ate("not") { "is not".into() } else { "is".into() }
            } else if let Some(o) = ["==", "!=", "<=", ">=", "<", ">"].iter().find(|o| self.is(o)) {
                self.p += 1;
                o.to_string()
            } else {
                break;
            };
            ops.push(op);
            v.push(self.bits(0)?);
        }
        Ok(if ops.is_empty() { v.pop().unwrap() } else { X::Cmp(v, ops) })
    }
    // |  ^  &  << >>  + -  * / // %
    fn bits(&mut self, level: usize) -> Rr<X> {
        const L: &[&[&str]] = &[&["|"], &["^"], &["&"], &["<<", ">>"], &["+", "-"], &["*", "/", "//", "%", "@"]];
        if level == L.len() {
            return self.sign();
        }
        let mut a = self.bits(level + 1)?;
        while let Some(o) = L[level].iter().find(|o| self.is(o)) {
            self.p += 1;
            let b = self.bits(level + 1)?;
            a = X::Bin(o.to_string(), Box::new(a), Box::new(b));
        }
        Ok(a)
    }
    fn sign(&mut self) -> Rr<X> {
        for o in ["-", "+", "~"] {
            if self.ate(o) {
                let v = self.sign()?;
                return Ok(match (o, v) {
                    ("+", v) => v,
                    ("-", X::Num(n, d)) if !n.starts_with('-') => X::Num(format!("-{}", n), d),
                    ("-", v) => X::Un("-", Box::new(v)),
                    (_, v) => X::Un("~", Box::new(v)),
                });
            }
        }
        self.ate("await");
        let a = self.after()?;
        if self.ate("**") {
            let b = self.sign()?;
            return Ok(X::Bin("**".into(), Box::new(a), Box::new(b)));
        }
        Ok(a)
    }
    fn after(&mut self) -> Rr<X> {
        let mut a = self.atom()?;
        loop {
            if self.ate(".") {
                a = X::Dot(Box::new(a), self.name()?);
            } else if self.ate("(") {
                a = X::Call(Box::new(a), self.args()?);
            } else if self.ate("[") {
                let mut part = |p: &mut P| if p.is(":") || p.is("]") { Ok(None) } else { p.value_list().map(|x| Some(Box::new(x))) };
                let from = part(self)?;
                if self.ate(":") {
                    let to = part(self)?;
                    let by = if self.ate(":") { part(self)? } else { None };
                    self.need("]")?;
                    a = X::Cut(Box::new(a), from, to, by);
                } else {
                    self.need("]")?;
                    a = X::At(Box::new(a), from.ok_or((self.line(), "an empty [ ]".to_string()))?);
                }
            } else {
                return Ok(a);
            }
        }
    }
    fn args(&mut self) -> Rr<Vec<(Option<String>, X)>> {
        let mut v = Vec::new();
        while !self.is(")") {
            if self.is("*") || self.is("**") {
                let two = self.is("**");
                self.p += 1;
                v.push((two.then(|| "**".to_string()), X::Spread(Box::new(self.value()?))));
            } else if self.is_at(1, "=") {
                let n = self.name()?;
                self.p += 1;
                v.push((Some(n), self.value()?));
            } else {
                let e = self.value()?;
                let e = if self.is("for") || self.is("async") { self.rounds('g', e, None)? } else { e };
                v.push((None, e));
            }
            if !self.ate(",") {
                break;
            }
        }
        self.need(")")?;
        Ok(v)
    }
    fn rounds(&mut self, kind: char, out: X, val: Option<X>) -> Rr<X> {
        let mut rounds = Vec::new();
        while self.ate("for") {
            let t = self.targets()?;
            self.need("in")?;
            let list = self.either()?;
            let mut only = Vec::new();
            while self.ate("if") {
                only.push(self.either()?);
            }
            rounds.push((t, list, only));
        }
        Ok(X::Each(kind, Box::new(out), val.map(Box::new), rounds))
    }
    fn atom(&mut self) -> Rr<X> {
        let k = self.t[self.p].k.clone();
        self.p += 1;
        match k {
            K::Num(n) => {
                if n.ends_with(['j', 'J']) {
                    return self.no("complex numbers");
                }
                let low = n.to_lowercase();
                if let Some((r, base)) = [("0x", 16), ("0b", 2), ("0o", 8)].iter().find_map(|(p, b)| low.strip_prefix(p).map(|r| (r, *b))) {
                    if base == 8 {
                        return Ok(X::Num(u64::from_str_radix(r, 8).unwrap_or(0).to_string(), false));
                    }
                    return Ok(X::Num(low, false));
                }
                let decimal = low.contains(['.', 'e']);
                let n = if low.ends_with('.') { format!("{}0", low) } else if low.starts_with('.') { format!("0{}", low) } else { low };
                Ok(X::Num(n, decimal))
            }
            K::Str(s) => Ok(X::Str(s)),
            K::Fmt(b) => Ok(X::Fmt(b)),
            K::Name(n) => match n.as_str() {
                "True" => Ok(X::Yes(true)),
                "False" => Ok(X::Yes(false)),
                "None" => Ok(X::None),
                "await" => self.after(),
                "if" | "else" | "for" | "in" | "is" | "and" | "or" | "not" | "return" | "def" | "class" | "while" | "with" | "import" | "elif" | "except" | "lambda" => {
                    self.p -= 1;
                    self.no(format!("I didn't expect {} here", n))
                }
                _ => Ok(X::Var(n)),
            },
            K::Op(o) if o == "(" => {
                if self.ate(")") {
                    return Ok(X::Tuple(vec![]));
                }
                let e = self.value_list()?;
                let e = if self.is("for") { self.rounds('g', e, None)? } else { e };
                self.need(")")?;
                Ok(e)
            }
            K::Op(o) if o == "[" => {
                let mut v = Vec::new();
                while !self.is("]") {
                    let star = self.ate("*");
                    let e = self.value()?;
                    if self.is("for") {
                        let r = self.rounds('l', e, None)?;
                        self.need("]")?;
                        return Ok(r);
                    }
                    v.push(if star { X::Spread(Box::new(e)) } else { e });
                    if !self.ate(",") {
                        break;
                    }
                }
                self.need("]")?;
                Ok(X::List(v))
            }
            K::Op(o) if o == "{" => {
                let (mut d, mut s) = (Vec::new(), Vec::new());
                while !self.is("}") {
                    if self.ate("**") {
                        let e = self.bits(0)?;
                        d.push((X::Spread(Box::new(e)), X::None));
                    } else {
                        let k = self.value()?;
                        if self.ate(":") {
                            let v = self.value()?;
                            if self.is("for") {
                                let r = self.rounds('d', k, Some(v))?;
                                self.need("}")?;
                                return Ok(r);
                            }
                            d.push((k, v));
                        } else if self.is("for") {
                            let r = self.rounds('s', k, None)?;
                            self.need("}")?;
                            return Ok(r);
                        } else {
                            s.push(k);
                        }
                    }
                    if !self.ate(",") {
                        break;
                    }
                }
                self.need("}")?;
                Ok(if s.is_empty() { X::Dict(d) } else { X::Set(s) })
            }
            K::Op(o) if o == "..." => Ok(X::None),
            _ => {
                self.p -= 1;
                self.no(format!("I didn't expect {} here", self.show()))
            }
        }
    }
}

// the """words""" at the top of a function become the note above it
fn said_first(body: &mut Vec<S>) -> Option<String> {
    match body.first().map(|s| &s.d) {
        Some(D::Do(X::Str(t))) => {
            let t = t.clone();
            body.remove(0);
            Some(t)
        }
        _ => None,
    }
}
// price: float   names: List[str]   who: Optional[User]
pub fn kind_of(e: &X) -> Kd {
    match e {
        X::Var(n) | X::Dot(_, n) => match n.as_str() {
            "int" => Kd::Is(T::Int),
            "float" | "Decimal" => Kd::Is(T::Float),
            "str" => Kd::Is(T::Text),
            "bool" => Kd::Is(T::Bool),
            "list" | "List" | "Sequence" | "Iterable" | "tuple" => Kd::Is(T::List(Box::new(T::Unk))),
            "dict" | "Dict" => Kd::Is(T::Dict(Box::new(T::Unk), Box::new(T::Unk))),
            "set" | "Set" => Kd::Is(T::Set(Box::new(T::Unk))),
            "Any" | "object" => Kd::Any,
            _ => Kd::Named(n.clone()),
        },
        X::None => Kd::Is(T::Nil),
        X::Str(s) => one_value(s).map_or(Kd::Any, |x| kind_of(&x)),
        X::At(a, i) => {
            let head = match &**a { X::Var(n) | X::Dot(_, n) => n.as_str(), _ => "" };
            let parts: Vec<Kd> = match &**i { X::Tuple(v) => v.iter().map(kind_of).collect(), x => vec![kind_of(x)] };
            let one = |k: usize| Box::new(parts.get(k).cloned().unwrap_or(Kd::Any));
            match head {
                "list" | "List" | "Sequence" | "Iterable" | "Iterator" | "Generator" => Kd::List(one(0)),
                "set" | "Set" | "frozenset" => Kd::Set(one(0)),
                "dict" | "Dict" | "defaultdict" | "Mapping" => Kd::Dict(one(0), one(1)),
                "Optional" => Kd::Maybe(one(0)),
                "tuple" | "Tuple" => if matches!(&**i, X::Tuple(v) if v.last() == Some(&X::None)) { Kd::List(one(0)) } else { Kd::Tup(parts) },
                _ => Kd::Any,
            }
        }
        X::Bin(o, a, b) if o == "|" => match (kind_of(a), kind_of(b)) {
            (Kd::Is(T::Nil), k) | (k, Kd::Is(T::Nil)) => Kd::Maybe(Box::new(k)),
            (Kd::Is(T::Int), Kd::Is(T::Float)) | (Kd::Is(T::Float), Kd::Is(T::Int)) => Kd::Is(T::Real),
            _ => Kd::Any,
        },
        _ => Kd::Any,
    }
}
