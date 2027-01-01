use std::fmt::Write;
struct Order<'a> { id: f64, who: std::borrow::Cow<'a, str>, total: f64, paid: bool }
fn text(o: &mut String, t: &str) { o.push('"'); for c in t.chars() { match c { '"' => o.push_str("\\\""), '\\' => o.push_str("\\\\"), '\n' => o.push_str("\\n"), c if c < ' ' => { let _ = write!(o, "\\u{:04x}", c as u32); } c => o.push(c) } } o.push('"'); }
struct R<'a> { s: &'a str, i: usize }
impl<'a> R<'a> {
    fn sp(&mut self) { while self.s.as_bytes().get(self.i).map_or(false, |c| *c <= b' ') { self.i += 1 } }
    fn eat(&mut self, c: u8) -> bool { self.sp(); let y = self.s.as_bytes().get(self.i) == Some(&c); if y { self.i += 1 } y }
    fn txt(&mut self) -> std::borrow::Cow<'a, str> {
        assert!(self.eat(b'"'));
        let b = self.s.as_bytes(); let a = self.i;
        while b[self.i] != b'"' && b[self.i] != b'\\' { self.i += 1 }
        if b[self.i] == b'"' { self.i += 1; return self.s[a..self.i - 1].into(); }
        let mut o = self.s[a..self.i].to_string();
        loop { match b[self.i] { b'"' => { self.i += 1; return o.into(); } b'\\' => { self.i += 2; o.push(match b[self.i - 1] { b'n' => '\n', b't' => '\t', c => c as char }); } _ => { let c = self.s[self.i..].chars().next().unwrap(); o.push(c); self.i += c.len_utf8(); } } }
    }
    fn num(&mut self) -> f64 { self.sp(); let b = self.s.as_bytes(); let a = self.i; while matches!(b.get(self.i), Some(b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')) { self.i += 1 } self.s[a..self.i].parse().unwrap() }
}
fn main() {
    let mut s = 3u64;
    let orders: Vec<Order> = (0..400000).map(|i| { s = s * 16807 % 2147483647; Order { id: i as f64, who: format!("customer {}", s % 9000).into(), total: (s % 100000) as f64 / 100.0, paid: s % 3 == 0 } }).collect();
    let mut o = String::with_capacity(orders.len() * 64);
    o.push('[');
    for (i, x) in orders.iter().enumerate() { if i > 0 { o.push(','); } let _ = write!(o, "{{\"id\":{},\"who\":", x.id); text(&mut o, &x.who); let _ = write!(o, ",\"total\":{},\"paid\":{}}}", x.total, x.paid); }
    o.push(']');
    let mut r = R { s: &o, i: 0 };
    let mut back: Vec<Order> = Vec::with_capacity(orders.len());
    r.eat(b'[');
    while !r.eat(b']') {
        r.eat(b',');
        let mut x = Order { id: 0.0, who: "".into(), total: 0.0, paid: false };
        r.eat(b'{');
        while !r.eat(b'}') { r.eat(b','); let k = r.txt(); r.eat(b':'); match &*k { "id" => x.id = r.num(), "who" => x.who = r.txt(), "total" => x.total = r.num(), _ => { r.sp(); x.paid = r.s.as_bytes()[r.i] == b't'; r.i += if x.paid { 4 } else { 5 }; } } }
        back.push(x);
    }
    let (mut paid, mut n) = (0.0, 0);
    for o in &back { if o.paid { paid += o.total; n += o.who.chars().count(); } }
    println!("{} {} {} {}", o.len(), back.len(), n, (paid * 100.0f64).round() / 100.0);
}
