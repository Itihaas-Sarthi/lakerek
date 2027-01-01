
// ---- quicker JSON ----
// every value puts its JSON straight onto the end of one text
trait Js {
    fn js_to(&self, o: &mut String);
    fn js(&self) -> String { let mut o = String::new(); self.js_to(&mut o); o }
}
thread_local! {
    static JS_DEPTH: Cell<u32> = Cell::new(0);
}
fn put_quoted(o: &mut String, s: &str) {
    o.push('"');
    let mut from = 0;
    for (i, c) in s.bytes().enumerate() {
        if c >= 0x20 && c != b'"' && c != b'\\' { continue; }
        o.push_str(&s[from..i]);
        from = i + 1;
        match c {
            b'"' => o.push_str("\\\""),
            b'\\' => o.push_str("\\\\"),
            b'\n' => o.push_str("\\n"),
            b'\r' => o.push_str("\\r"),
            b'\t' => o.push_str("\\t"),
            c => o.push_str(&format!("\\u{:04x}", c)),
        }
    }
    o.push_str(&s[from..]);
    o.push('"');
}
impl Js for f64 {
    fn js_to(&self, o: &mut String) { if self.is_finite() { put_num(o, *self) } else { o.push_str("null") } }
}
impl Js for String {
    fn js_to(&self, o: &mut String) { put_quoted(o, self) }
}
impl Js for bool {
    fn js_to(&self, o: &mut String) { o.push_str(if *self { "true" } else { "false" }) }
}
impl<T: Js> Js for std::rc::Rc<RefCell<Vec<T>>> {
    fn js_to(&self, o: &mut String) {
        o.push('[');
        for (i, x) in self.borrow().iter().enumerate() {
            if i > 0 { o.push(','); }
            x.js_to(o);
        }
        o.push(']');
    }
}
impl<T: Js> Js for Dct<T> {
    fn js_to(&self, o: &mut String) {
        o.push('{');
        for (i, (k, v)) in self.borrow().0.iter().enumerate() {
            if i > 0 { o.push(','); }
            put_quoted(o, k);
            o.push(':');
            v.js_to(o);
        }
        o.push('}');
    }
}
impl<T: Js> Js for Th<T> {
    fn js_to(&self, o: &mut String) {
        let d = JS_DEPTH.with(|d| d.replace(d.get() + 1));
        match &self.0 {
            Some(r) if d < 60 => r.borrow().js_to(o), // a thing that holds itself would never end
            _ => o.push_str("null"),
        }
        JS_DEPTH.with(|x| x.set(d));
    }
}

// read_things without making a tree first. This only takes text where everything is there and of the right kind: at
// anything else it stops, and  read_as  reads it again the careful way, which knows what to say about it
fn read_quick<T: Take>(s: &str) -> Option<T> {
    let mut r = JRead { b: s.trim_start_matches('\u{feff}').as_bytes(), i: 0, depth: 0 };
    let v = T::quick(&mut r)?;
    r.ws();
    if r.i == r.b.len() { Some(v) } else { None }
}
impl<'a> JRead<'a> {
    fn open(&mut self, c: u8) -> Option<()> {
        self.ws();
        self.depth += 1;
        if self.depth > 100 || self.b.get(self.i) != Some(&c) { return None; }
        self.i += 1;
        Some(())
    }
    // nothing in it
    fn shut(&mut self, c: u8) -> bool {
        self.ws();
        let y = self.b.get(self.i) == Some(&c);
        if y { self.i += 1; self.depth -= 1; }
        y
    }
    // a comma, or the end
    #[inline]
    fn more(&mut self, end: u8) -> Option<bool> {
        self.ws();
        let c = *self.b.get(self.i)?;
        self.i += 1;
        if c == b',' { return Some(true); }
        if c != end { return None; }
        self.depth -= 1;
        Some(false)
    }
    // "name":
    #[inline]
    fn name_here(&mut self) -> Option<&'a str> {
        self.ws();
        if *self.b.get(self.i)? != b'"' { return None; }
        let from = self.i + 1;
        let mut i = from;
        while { let c = *self.b.get(i)?; if c == b'\\' || c < 0x20 { return None; } c != b'"' } { i += 1; }
        self.i = i + 1;
        self.ws();
        if *self.b.get(self.i)? != b':' { return None; }
        self.i += 1;
        std::str::from_utf8(&self.b[from..i]).ok()
    }
    // a name this thing doesn't have: its value is only walked over
    fn other(&mut self, name: &str, parts: &[&str]) -> Option<()> {
        let low = name.to_lowercase();
        if parts.contains(&low.as_str()) { return None; }
        self.value().map(|_| ())
    }
    // up to 15 digits and a point are exact: one division by a power of ten gives the nearest number, as reading it slowly does
    fn number_here(&mut self) -> Option<f64> {
        self.ws();
        let from = self.i;
        let mut i = from;
        let less = self.b.get(i) == Some(&b'-');
        if less { i += 1; }
        let (mut n, mut digits, mut after, mut point) = (0u64, 0u32, 0usize, false);
        while let Some(&c) = self.b.get(i) {
            if c.is_ascii_digit() {
                n = n.wrapping_mul(10).wrapping_add((c - b'0') as u64);
                digits += 1;
                after += point as usize;
            } else if c == b'.' && !point && digits > 0 {
                point = true;
            } else if matches!(c, b'-' | b'+' | b'.' | b'e' | b'E') {
                digits = 99;
                break;
            } else {
                break;
            }
            i += 1;
        }
        if digits == 0 || digits > 15 || point && after == 0 {
            if !matches!(self.b.get(from)?, b'0'..=b'9' | b'-' | b'+' | b'.') { return None; }
            return if let J::Num(n) = self.value()? { Some(n) } else { None };
        }
        self.i = i;
        const TENS: [f64; 16] = [1.0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15];
        let x = if after == 0 { n as f64 } else { n as f64 / TENS[after] };
        Some(if less { -x } else { x })
    }
}
