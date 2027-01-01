// lakerek convert: turns one value of the other program (a sum, a call, a text with names in it) into Lakerek.
use crate::convert::*;
use crate::convert_kinds::*;
use crate::convert_write::*;

type Args<'a> = &'a [(Option<String>, X)];

fn one(s: impl Into<String>) -> C {
    (s.into(), 9)
}
fn no<T>(s: impl Into<String>) -> Rr<T> {
    Err(s.into())
}
fn b(x: X) -> Box<X> {
    Box::new(x)
}
fn v(n: &str) -> X {
    X::Var(n.to_string())
}
fn hug(c: &C, p: u8) -> String {
    if c.1 < p { format!("({})", c.0) } else { c.0.clone() }
}
fn whole(e: &X) -> Option<i64> {
    match e { X::Num(n, false) => n.parse().ok(), X::Un("-", x) => whole(x).map(|n| -n), _ => None }
}
fn uses(e: &X, name: &str) -> bool {
    let mut y = false;
    look_x(e, &mut |x| y |= is_var(x, name));
    y
}
fn easy(c: &str) -> bool {
    c.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.'))
}
// the digits the way Lakerek reads them:  1_000  0xff  1e6  .5
fn digits(n: &str) -> Rr<String> {
    let t = n.replace('_', "").trim_end_matches('n').to_lowercase();
    for (front, by) in [("0x", 16), ("0b", 2), ("0o", 8)] {
        if let Some(t) = t.strip_prefix(front) { return i64::from_str_radix(t, by).map(|n| n.to_string()).map_err(|_| "this number".into()) }
    }
    if t.contains('e') {
        let f: f64 = t.parse().map_err(|_| "this number".to_string())?;
        return Ok(if f.abs() < 1e15 && f.abs() > 1e-6 { format!("{}", f) } else { t.replace("e+", "e") });
    }
    let t = if t.starts_with('.') { format!("0{}", t) } else { t };
    Ok(if t.ends_with('.') { format!("{}0", t) } else { t })
}
// words inside { } of a text get ' ' around them
fn inside(c: &str) -> Option<String> {
    let k: Vec<char> = c.chars().collect();
    let (mut o, mut i) = (String::new(), 0);
    while i < k.len() {
        match k[i] {
            '{' | '}' | '\\' | '\n' => return None,
            '"' => {
                let mut t = String::new();
                i += 1;
                while i < k.len() && k[i] != '"' {
                    if matches!(k[i], '\\' | '{' | '}' | '\'') { return None }
                    t.push(k[i]);
                    i += 1;
                }
                o.push_str(&format!("'{}'", t));
            }
            '\'' => {
                o.push('\'');
                i += 1;
                while i < k.len() && k[i] != '\'' {
                    if matches!(k[i], '\\' | '{' | '}' | '"') { return None }
                    o.push(k[i]);
                    i += 1;
                }
                o.push('\'');
            }
            c => o.push(c),
        }
        i += 1;
    }
    Some(o)
}

impl W {
    // ---- texts with values in them ----
    pub fn glue(&mut self, p: Vec<Pc>) -> Rr<C> {
        let mut v: Vec<Pc> = Vec::new();
        for x in p {
            if let (Some(Pc::Say(a)), Pc::Say(b)) = (v.last_mut(), &x) { a.push_str(b); continue }
            if matches!(&x, Pc::Say(s) if s.is_empty()) { continue }
            v.push(x);
        }
        match &v[..] {
            [] => return Ok(one("\"\"")),
            [Pc::Say(s)] => return lit(s),
            [Pc::Is(c, l, true)] if l.is_empty() => return Ok(c.clone()),
            [Pc::Is(c, l, false)] if l.is_empty() => return Ok(one(format!("text({})", c.0))),
            _ => {}
        }
        // as much as can be goes inside one text, the rest is put on with +
        let mut parts: Vec<String> = Vec::new();
        let mut o = String::new();
        for x in &v {
            match x {
                Pc::Say(s) => {
                    if s.contains(['{', '}', '\\']) || s.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\t')) {
                        if !o.is_empty() { parts.push(text_in_pieces(&std::mem::take(&mut o))) }
                        parts.push(lit(s)?.0);
                        continue;
                    }
                    o.push_str(&s.replace('"', "\\\"").replace('\n', "\\n").replace('\t', "\\t"));
                }
                Pc::Is(c, l, text) => {
                    let t = inside(&c.0).filter(|t| !(!l.is_empty() && (c.1 == 0 || t.contains('\'') || t.parse::<f64>().is_ok()) || c.1 == 0 && t.contains(':')));
                    let Some(t) = t else {
                        if !o.is_empty() { parts.push(text_in_pieces(&std::mem::take(&mut o))) }
                        parts.push(if !l.is_empty() { let c = self.hold(c.clone())?; format!("\"{{{}:{}}}\"", c.0, l) } else if parts.is_empty() && !text { format!("text({})", c.0) } else { hug(c, 6) });
                        continue;
                    };
                    o.push_str(&if l.is_empty() { format!("{{{}}}", t) } else { format!("{{{}:{}}}", t, l) });
                }
            }
        }
        if !o.is_empty() { parts.push(text_in_pieces(&o)) }
        if parts.len() == 1 { let t = parts.remove(0); let p = if t.starts_with(['"', '\'']) && !t.contains("\" + ") && !t.contains("' + ") { 9 } else { 5 }; return Ok((t, p)) }
        Ok((parts.join(" + "), 5))
    }
    // a value that needs a name of its own on the line before
    pub fn hold(&mut self, c: C) -> Rr<C> {
        if self.tight > 0 { return no("too much happens on this one line") }
        let n = self.new_name("piece");
        self.put(format!("{} = {}", n, c.0));
        Ok(one(n))
    }
    // sorted(only(...item...), item.x)  has two different items, so the inside one goes on a line before
    fn one_item(&mut self, c: String) -> Rr<String> {
        let two = c.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == "item");
        Ok(if two { self.hold(one(c))?.0 } else { c })
    }
    fn pointed(&mut self, c: &C) -> C {
        self.decimal = true;
        one(format!("with_point({})", c.0))
    }
    // how the other language shows this value.  deep: inside a list, where texts have ' ' around them
    pub fn show(&mut self, c: &C, t: &T, deep: bool) -> Rr<Vec<Pc>> {
        let is = |c: C, text: bool| vec![Pc::Is(c, String::new(), text)];
        let say = |s: &str| Pc::Say(s.to_string());
        Ok(match t {
            T::Text if deep => vec![say("'"), Pc::Is(c.clone(), String::new(), true), say("'")],
            T::Text => is(c.clone(), true),
            T::Int => is(c.clone(), false),
            T::Float => { let c = self.pointed(c); is(c, true) }
            T::Real if self.js => is(c.clone(), false),
            T::Real => { self.worth("Python shows this number with .0 when it's a decimal and without when it isn't. Here it always has it, so check it"); let c = self.pointed(c); is(c, true) }
            T::Bool if self.js => is(c.clone(), false),
            T::Bool => is((format!("if {} then \"True\" else \"False\"", c.0), 0), true),
            T::Nil => vec![say(if self.js { "null" } else { "None" })],
            T::List(e) => {
                let simple = matches!(**e, T::Int) || self.js && deep && false;
                if simple && !self.js { return Ok(is(c.clone(), false)) }
                if **e == T::Unk { self.worth("I couldn't tell what's in this list"); return Ok(is(c.clone(), false)) }
                let p = self.show(&one("item"), e, true)?;
                let g = if p.len() == 1 && matches!(&p[0], Pc::Is(_, l, _) if l.is_empty()) { c.0.clone() } else { let g = self.glue(p)?; format!("each({}, {})", c.0, g.0) };
                let j = Pc::Is(if matches!(**e, T::Bool | T::Float) || !self.js && **e == T::Real { let p = self.show(&one("item"), e, true)?; let g = self.glue(p)?; one(format!("join(each({}, {}), \", \")", c.0, g.0)) } else { one(format!("join({}, \", \")", g)) }, String::new(), true);
                if self.js {
                    self.worth("Node puts a long list on several lines. Here it stays on one");
                    let g = self.glue(vec![say("[ "), j, say(" ]")])?;
                    if !easy(&c.0) { return no("showing a list that's made on the same line") }
                    return Ok(is((format!("if length({}) = 0 then \"[]\" else {}", c.0, g.0), 0), true));
                }
                vec![say("["), j, say("]")]
            }
            T::Tup(ts) => {
                if !easy(&c.0) { return no("showing a row that's made on the same line") }
                let mut p = vec![say(if self.js { "[ " } else { "(" })];
                for (i, t) in ts.iter().enumerate() { if i > 0 { p.push(say(", ")) } p.extend(self.show(&one(format!("{}[{}]", c.0, i + 1)), t, true)?) }
                p.push(say(if self.js { " ]" } else if ts.len() == 1 { ",)" } else { ")" }));
                p
            }
            T::Set(e) => {
                if self.js { return no("showing a Set") }
                self.worth("Python shows a set in any order");
                let p = self.show(&one("item"), e, true)?;
                let g = self.glue(p)?;
                vec![say("{"), Pc::Is(one(format!("join(each({}, {}), \", \")", c.0, g.0)), String::new(), true), say("}")]
            }
            T::Dict(k, x) => {
                if !easy(&c.0) || **k != T::Text && !num(k) { return no("showing this dictionary") }
                if self.js && self.funs.iter().any(|f| any_x(&f.f.body, &mut |x| matches!(x, X::New(f, _) if word(f) == "Map"))) { return no("showing a Map or an object") }
                let mut p = if **k == T::Text && !self.js { vec![say("'"), Pc::Is(one("item"), String::new(), true), say("': ")] } else { vec![Pc::Is(one("item"), String::new(), true), say(": ")] };
                p.extend(self.show(&one(format!("{}[item]", c.0)), x, true)?);
                let g = self.glue(p)?;
                let j = Pc::Is(one(format!("join(each(keys({}), {}), \", \")", c.0, g.0)), String::new(), true);
                if self.js { vec![say("{ "), j, say(" }")] } else { vec![say("{"), j, say("}")] }
            }
            T::Rec(f) => {
                if !easy(&c.0) { return no("showing this right where it's made") }
                let mut p = vec![say(if self.js { "{ " } else { "{" })];
                for (i, (n, t)) in f.iter().enumerate() {
                    p.push(say(&format!("{}{}", if i > 0 { ", " } else { "" }, if self.js { format!("{}: ", n) } else { format!("'{}': ", n) })));
                    p.extend(self.show(&one(format!("{}.{}", c.0, self.part_name(n))), t, true)?);
                }
                p.push(say(if self.js { " }" } else { "}" }));
                p
            }
            T::Obj(k) => {
                let own = self.method(*k, "__str__").map(|m| (m, "__str__"));
                let deep_own = self.method(*k, "__repr__");
                if self.js {
                    if !deep && false { return no("") }
                    if !easy(&c.0) { return no("showing this thing right where it's made") }
                    let name = self.classes[*k].c.name.clone();
                    if self.classes[*k].poly { return no("showing a thing that comes in different kinds") }
                    let mut p = vec![say(&if self.classes[*k].plain { "{ ".to_string() } else { format!("{} {{ ", name) })];
                    let mut chain = vec![*k];
                    while let Some(b) = self.classes[*chain.last().unwrap()].base { chain.push(b) }
                    let f: Vec<(String, T)> = chain.iter().rev().flat_map(|c| self.classes[*c].fields.clone()).collect();
                    let f: Vec<(String, T)> = f.into_iter().filter(|f| !f.0.starts_with('#')).collect();
                    for (i, (n, t)) in f.iter().enumerate() { p.push(say(&format!("{}{}: ", if i > 0 { ", " } else { "" }, n))); p.extend(self.show(&one(format!("{}.{}", c.0, self.part_name(n))), t, true)?) }
                    p.push(say(" }"));
                    return Ok(p);
                }
                if own.is_some() && !deep || own.is_none() && deep_own.is_some() { return Ok(is(c.clone(), false)) }
                if self.classes[*k].plain {
                    if !easy(&c.0) { return no("showing this thing right where it's made") }
                    let mut p = vec![say(&format!("{}(", self.classes[*k].c.name))];
                    for (i, (n, t)) in self.classes[*k].fields.clone().iter().enumerate() { p.push(say(&format!("{}{}=", if i > 0 { ", " } else { "" }, n))); p.extend(self.show(&one(format!("{}.{}", c.0, self.part_name(n))), t, true)?) }
                    p.push(say(")"));
                    return Ok(p);
                }
                return no("Python shows the address of a thing here, and Lakerek shows what's in it");
            }
            T::Maybe(t) if !matches!(**t, T::Obj(_) | T::Rec(_)) && !num(t) => { self.worth(if self.js { "where JavaScript would show null or undefined, this shows an empty text" } else { "where Python would show None, this shows an empty text" }); self.show(c, t, deep)? }
            T::Maybe(_) => return no("this may be nothing, and then it can't be shown the same way"),
            T::Unk => { self.worth("I couldn't tell what kind of value this shows"); is(c.clone(), false) }
            _ => return no("I can't tell how this value is shown"),
        })
    }
    fn pieces(&mut self, e: &X, deep: bool) -> Rr<Vec<Pc>> {
        match e {
            X::Str(s) if !deep => return Ok(vec![Pc::Say(s.clone())]),
            X::Fmt(bits) if !deep => {
                let mut p = Vec::new();
                for x in bits {
                    match x { Bit::Say(s) => p.push(Pc::Say(s.clone())), Bit::Val(x, l) => p.extend(self.looked(x, l)?) }
                }
                return Ok(p);
            }
            X::Bin(o, a, c) if o == "+" && !deep && self.ty(e) == T::Text => {
                if !self.js && (self.ty(a) != T::Text && self.ty(a) != T::Unk || self.ty(c) != T::Text && self.ty(c) != T::Unk) { return no("text and something that isn't text") }
                let mut p = self.pieces(a, false)?;
                p.extend(if self.js { self.in_text(c)? } else { self.pieces(c, false)? });
                return Ok(p);
            }
            X::Bin(o, a, c) if o == "%" && !self.js && matches!(&**a, X::Str(_)) => return self.percent(a, c),
            X::Call(f, a) => match &**f {
                X::Var(n) if matches!(n.as_str(), "str" | "String") && a.len() == 1 && self.known(n).is_some() => { let t = self.plain_t(&a[0].1); if let (true, T::Obj(k)) = (self.js, &t) { if self.method(*k, "__str__").is_none() { return no("a thing put into a text") } let c = self.x(&a[0].1)?; return Ok(vec![Pc::Is(one(format!("text({})", c.0)), String::new(), true)]) } return if self.js { self.in_text(&a[0].1) } else { self.pieces(&a[0].1, false) } }
                X::Dot(o, m) if m == "format" && matches!(&**o, X::Str(_)) => { let X::Str(s) = &**o else { unreachable!() }; let s = s.clone(); return self.format(&s, a) }
                X::Dot(o, m) if m == "toFixed" && num(&self.ty(o)) => { let k = a.first().map_or(Some(0), |a| whole(&a.1)).ok_or("`toFixed` with a number I can't tell")?; self.worth("toFixed() of an amount exactly halfway, like 1.005, is rounded up here. JavaScript may round it down"); let c = self.x(o)?; return Ok(vec![Pc::Is(c, format!(".{}f", k), true)]) }
                // name.padEnd(8)   is   {name:<8}
                X::Dot(o, m) if matches!(m.as_str(), "padStart" | "padEnd" | "ljust" | "rjust" | "center") && self.plain_t(o) == T::Text && a.get(1).map_or(true, |x| x.1 == X::Str(" ".into())) && matches!(a.first().and_then(|x| whole(&x.1)), Some(1..=999)) => {
                    let n = whole(&a[0].1).unwrap();
                    if m == "center" { self.worth("when the spaces can't be the same on both sides, Python may put the extra one before the text. Lakerek puts it after") }
                    let side = match m.as_str() { "padStart" | "rjust" => '>', "center" => '^', _ => '<' };
                    let p = self.pieces(o, false)?;
                    if let [Pc::Is(c, l, t)] = &p[..] { if !l.starts_with(['<', '>', '^', '0']) && (easy(&c.0) || !l.is_empty()) { return Ok(vec![Pc::Is(c.clone(), format!("{}{}{}", side, n, l), *t)]) } }
                    let c = self.glue(p)?;
                    return self.fit(c, true, ' ', side, &n.to_string());
                }
                X::Dot(o, m) if m == "toString" && a.is_empty() && !matches!(self.plain_t(o), T::Obj(_)) => return self.in_text(o),
                _ => {}
            },
            _ => {}
        }
        let t = self.ty(e);
        // a list that's made here gets a name first when it has to be named twice
        let mut c = self.x(e)?;
        let twice = matches!(&t, T::Tup(_) | T::Dict(..) | T::Rec(_)) || matches!(&t, T::List(_)) && self.js || matches!(&t, T::Obj(k) if self.js || self.classes[*k].plain);
        if twice && !easy(&c.0) && self.tight == 0 { let n = self.new_name("shown"); self.put(format!("{} = {}", n, c.0)); c = one(n) }
        self.show(&c, &t, deep)
    }
    // in JavaScript a list in a text looks different from a list that's logged
    fn in_text(&mut self, e: &X) -> Rr<Vec<Pc>> {
        match self.ty(e) {
            T::List(t) if num(&t) || *t == T::Text => { let c = self.x(e)?; Ok(vec![Pc::Is(one(format!("join({}, \",\")", c.0)), String::new(), true)]) }
            T::Obj(k) if self.method(k, "__str__").is_some() => { let c = self.x(e)?; Ok(vec![Pc::Is(c, String::new(), false)]) }
            T::List(_) | T::Dict(..) | T::Rec(_) | T::Obj(_) | T::Tup(_) | T::Set(_) => no("a whole thing put into a text"),
            _ => self.pieces(e, false),
        }
    }
    // as text, the way str() or `${ }` makes it
    pub fn say(&mut self, e: &X) -> Rr<C> {
        let p = if self.js { self.in_text(e)? } else { self.pieces(e, false)? };
        self.glue(p)
    }
    // {price:>8.2f}
    fn looked(&mut self, x: &X, look: &str) -> Rr<Vec<Pc>> {
        if look.is_empty() { return if self.js { self.in_text(x) } else { self.pieces(x, false) } }
        if look.starts_with('!') { return if look == "!r" { self.pieces(x, true) } else if look == "!s" { self.pieces(x, false) } else { no("this way of showing a value") } }
        let k: Vec<char> = look.chars().collect();
        let mut i = 0;
        let (mut fill, mut side) = (' ', ' ');
        if k.len() > 1 && matches!(k[1], '<' | '>' | '^') { fill = k[0]; side = k[1]; i = 2 } else if matches!(k[0], '<' | '>' | '^') { side = k[0]; i = 1 }
        if matches!(k.get(i), Some('+' | '-' | ' ' | '#' | '=')) && k[i] != '-' { return no("this way of showing a number") }
        if k.get(i) == Some(&'0') && side == ' ' { fill = '0'; side = '>'; i += 1 }
        let mut n = |i: &mut usize| { let mut t = String::new(); while k.get(*i).map_or(false, |c| c.is_ascii_digit()) { t.push(k[*i]); *i += 1 } t };
        let wide = n(&mut i);
        let comma = matches!(k.get(i), Some(',' | '_'));
        if k.get(i) == Some(&'_') { return no("this way of showing a number") }
        i += comma as usize;
        let mut after = String::new();
        if k.get(i) == Some(&'.') { i += 1; after = n(&mut i) }
        let kind = k.get(i).copied();
        if i + 1 < k.len() || k.iter().any(|c| *c == '{') { return no("this way of showing a value") }
        let t = self.ty(x);
        let main = match (kind, comma, after.is_empty()) {
            (Some('%'), false, _) => format!("%{}", if after.is_empty() { "6".into() } else { after }),
            (Some('f'), c, e) => { self.worth("an amount exactly halfway, like 0.125, is rounded up here. Python may round it down"); format!("{}.{}f", if c { "," } else { "" }, if e { "6".into() } else { after }) }
            (Some('d') | None, true, true) => ",".into(),
            (Some('x'), false, true) => "x".into(),
            (Some('b'), false, true) => "b".into(),
            (Some('d') | None | Some('s'), false, true) => String::new(),
            (None | Some('s'), false, false) if t == T::Text => { let c = self.x(x)?; let c = one(format!("{}[1 to {}]", hug(&c, 9), after)); return self.fit(c, true, fill, side, &wide) }
            _ => return no("this way of showing a value"),
        };
        if main == "," && !matches!(t, T::Int | T::Unk) && !self.js { return no("a comma in a number that may have decimals") }
        let text = t == T::Text;
        if main.is_empty() && !matches!(t, T::Text | T::Int | T::Unk) {
            let c = { let p = self.pieces(x, false)?; self.glue(p)? };
            return self.fit(c, true, fill, side, &wide);
        }
        let c = self.x(x)?;
        if wide.is_empty() { return Ok(vec![Pc::Is(c, main, text)]) }
        if fill == '0' && side == '>' && main.is_empty() && wide.len() < 3 && num(&t) { return Ok(vec![Pc::Is(c, format!("0{}", wide), false)]) }
        if fill != ' ' || wide.len() > 3 {
            let c = if main.is_empty() { if text { c } else { one(format!("text({})", c.0)) } } else { self.glue(vec![Pc::Is(c, main, text), Pc::Say(String::new())])? };
            return self.fit(c, true, fill, if side == ' ' { if text { '<' } else { '>' } } else { side }, &wide);
        }
        let side = if side == ' ' { if text { '<' } else { '>' } } else { side };
        Ok(vec![Pc::Is(c, format!("{}{}{}", side, wide, main), text)])
    }
    fn fit(&mut self, c: C, text: bool, fill: char, side: char, wide: &str) -> Rr<Vec<Pc>> {
        if wide.is_empty() { return Ok(vec![Pc::Is(c, String::new(), text)]) }
        if fill == ' ' {
            let c = if easy(&c.0) { c } else { match side { '^' => return Ok(vec![Pc::Is(one(format!("middle({}, {})", c.0, wide)), String::new(), true)]), '>' => return Ok(vec![Pc::Is(one(format!("left_pad({}, {}, \" \")", c.0, wide)), String::new(), true)]), _ => return Ok(vec![Pc::Is(one(format!("right_pad({}, {}, \" \")", c.0, wide)), String::new(), true)]) } };
            return Ok(vec![Pc::Is(c, format!("{}{}", if side == ' ' { '<' } else { side }, wide), text)]);
        }
        let f = lit(&fill.to_string())?.0;
        Ok(vec![Pc::Is(one(match side { '^' => return no("words in the middle with other letters around them"), '>' => format!("left_pad({}, {}, {})", c.0, wide, f), _ => format!("right_pad({}, {}, {})", c.0, wide, f) }), String::new(), true)])
    }
    // "%s has %d" % (name, n)
    fn percent(&mut self, a: &X, vals: &X) -> Rr<Vec<Pc>> {
        let X::Str(s) = a else { return no("this way of showing values") };
        let vals = match vals { X::Tuple(v) => v.clone(), x => vec![x.clone()] };
        let k: Vec<char> = s.chars().collect();
        let (mut p, mut i, mut n) = (Vec::new(), 0, 0);
        while i < k.len() {
            if k[i] != '%' { p.push(Pc::Say(k[i].to_string())); i += 1; continue }
            i += 1;
            if k.get(i) == Some(&'%') { p.push(Pc::Say("%".into())); i += 1; continue }
            let mut look = String::new();
            let left = k.get(i) == Some(&'-');
            i += left as usize;
            while i < k.len() && (k[i].is_ascii_digit() || k[i] == '.') { look.push(k[i]); i += 1 }
            let end = *k.get(i).ok_or("this way of showing values")?;
            i += 1;
            let x = vals.get(n).ok_or("this way of showing values")?.clone();
            n += 1;
            let look = match end { 's' if look.is_empty() => String::new(), 's' => format!("{}{}", if left { '<' } else { '>' }, look), 'd' | 'i' if look.is_empty() => String::new(), 'd' | 'i' => format!("{}{}d", if left { "<" } else { "" }, look), 'f' => format!("{}{}f", if left { "<" } else { "" }, look), 'x' => "x".into(), _ => return no("this way of showing values") };
            p.extend(self.looked(&x, &look)?);
        }
        Ok(p)
    }
    // "{} and {name:>5}".format(...)
    fn format(&mut self, s: &str, a: Args) -> Rr<Vec<Pc>> {
        let k: Vec<char> = s.chars().collect();
        let (mut p, mut i, mut n) = (Vec::new(), 0, 0);
        while i < k.len() {
            if (k[i] == '{' || k[i] == '}') && k.get(i + 1) == Some(&k[i]) { p.push(Pc::Say(k[i].to_string())); i += 2; continue }
            if k[i] != '{' { p.push(Pc::Say(k[i].to_string())); i += 1; continue }
            let end = (i..k.len()).find(|j| k[*j] == '}').ok_or("this way of showing values")?;
            let t: String = k[i + 1..end].iter().collect();
            i = end + 1;
            let (who, look) = t.split_once(':').unwrap_or((&t, ""));
            let x = if who.is_empty() { n += 1; a.get(n - 1).cloned() } else if let Ok(k) = who.parse::<usize>() { a.get(k).cloned() } else { a.iter().find(|x| x.0.as_deref() == Some(who)).cloned() };
            let x = x.ok_or("this way of showing values")?.1;
            p.extend(self.looked(&x, look)?);
        }
        Ok(p)
    }

    // ---- checks ----
    pub fn truth(&mut self, e: &X, yes: bool) -> Rr<C> {
        let pick = |a: String, b: String| -> Rr<C> { Ok((if yes { a } else { b }, 4)) };
        match e {
            X::Un("not", x) => return self.truth(x, !yes),
            X::And(v) | X::Or(v) => {
                let and = matches!(e, X::And(_)) == yes;
                let p = if and { 2 } else { 1 };
                let c: Rr<Vec<String>> = v.iter().map(|x| { let c = self.truth(x, yes)?; Ok(if c.1 == p { c.0 } else { hug(&c, p + 1) }) }).collect();
                return Ok((c?.join(if and { " and " } else { " or " }), p));
            }
            X::Yes(y) => return Ok(one(if *y == yes { "true" } else { "false" })),
            X::Cmp(v, o) if v.len() == 2 && !yes => {
                let f = match o[0].as_str() { "==" => "!=", "!=" => "==", "<" => ">=", ">" => "<=", "<=" => ">", ">=" => "<", "in" => "not in", "not in" => "in", "is" => "is not", "is not" => "is", _ => return no("this check") };
                return self.x(&X::Cmp(v.clone(), vec![f.to_string()]));
            }
            // counts[word]  that may not be there, in JavaScript
            X::At(d, k) if self.js && matches!(self.plain_t(d), T::Dict(..)) => {
                let T::Dict(_, t) = self.plain_t(d) else { unreachable!() };
                let (d, k) = (self.x(d)?, self.key(k)?);
                return match *t {
                    t if num(&t) => pick(format!("({}[{}] or 0) != 0", d.0, k.0), format!("({}[{}] or 0) = 0", d.0, k.0)),
                    T::Text => pick(format!("({}[{}] or \"\") != \"\"", d.0, k.0), format!("({}[{}] or \"\") = \"\"", d.0, k.0)),
                    T::Bool => pick(format!("({}[{}] or false)", d.0, k.0), format!("not ({}[{}] or false)", d.0, k.0)),
                    _ => Ok((if yes { format!("{} has {}", d.0, k.0) } else { format!("not ({} has {})", d.0, k.0) }, if yes { 4 } else { 3 })),
                };
            }
            X::Call(f, a) if matches!(&**f, X::Dot(d, m) if m == "get" && a.len() == 1 && matches!(self.plain_t(d), T::Dict(..))) => {
                let X::Dot(d, _) = &**f else { unreachable!() };
                return self.truth(&X::At(d.clone(), b(a[0].1.clone())), yes).or_else(|_| { let T::Dict(_, t) = self.plain_t(d) else { return no("this check") }; let (d, k) = (self.x(d)?, self.key(&a[0].1)?); match *t { t if num(&t) => pick(format!("({}[{}] or 0) != 0", d.0, k.0), format!("({}[{}] or 0) = 0", d.0, k.0)), T::Text => pick(format!("({}[{}] or \"\") != \"\"", d.0, k.0), format!("({}[{}] or \"\") = \"\"", d.0, k.0)), T::Bool => no("this check"), _ => Ok((if yes { format!("{} has {}", d.0, k.0) } else { format!("not ({} has {})", d.0, k.0) }, if yes { 4 } else { 3 })) } });
            }
            _ => {}
        }
        let t = self.ty(e);
        let c = self.x(e)?;
        match t {
            T::Bool => Ok(if yes { c } else { (format!("not {}", hug(&c, 5)), 3) }),
            t if num(&t) => pick(format!("{} != 0", hug(&c, 5)), format!("{} = 0", hug(&c, 5))),
            T::Text => pick(format!("{} != \"\"", hug(&c, 5)), format!("{} = \"\"", hug(&c, 5))),
            T::Maybe(t) if *t == T::Text => pick(format!("{} != \"\"", hug(&c, 5)), format!("{} = \"\"", hug(&c, 5))),
            T::List(_) | T::Set(_) | T::Dict(..) if !self.js => pick(format!("length({}) > 0", c.0), format!("length({}) = 0", c.0)),
            T::Maybe(t) if matches!(*t, T::List(_)) && !self.js => pick(format!("length({}) > 0", c.0), format!("length({}) = 0", c.0)),
            T::Maybe(t) if matches!(*t, T::Obj(_) | T::Rec(_)) => pick(format!("{} is not nothing", c.0), format!("{} is nothing", c.0)),
            T::Unk => no("I can't tell what kind of value this checks"),
            T::Maybe(_) => no("this checks for zero and for nothing at the same time"),
            _ => no("this check is always the same"),
        }
    }
    // the same, but it's sure to be yes or no already
    fn cond(&mut self, e: &X) -> Rr<C> {
        self.truth(e, true)
    }

    // ---- places in lists and dictionaries ----
    pub fn index(&mut self, a: &X, i: &X) -> Rr<String> {
        if let Some(k) = whole(i) { return Ok(k.to_string()) }
        if let X::Un("-", k) = i { let (l, c) = (self.x(a)?, self.x(k)?); return Ok(format!("length({}) - {}", l.0, hug(&c, 6))) }
        // items[len(items) - 1]
        if let X::Bin(o, l, k) = i { if o == "-" && whole(k) == Some(1) && self.is_length(l, a) { return Ok("-1".into()) } }
        let t = self.ty(i);
        if t == T::Text { return no("a list with a text as the place") }
        if !matches!(t, T::Int | T::Unk) && !self.js { return no("a place that may not be a whole number") }
        self.plus(i, 0)
    }
    fn is_length(&self, e: &X, a: &X) -> bool {
        match e {
            X::Dot(o, m) if self.js && m == "length" => **o == *a,
            X::Call(f, x) if !self.js && is_var(f, "len") => x.len() == 1 && x[0].1 == *a,
            _ => false,
        }
    }
    pub fn key(&mut self, k: &X) -> Rr<C> {
        match self.ty(k) {
            T::Text => self.x(k),
            T::Unk => { self.worth("I couldn't tell if this key is a text. In Lakerek it has to be"); self.x(k) }
            T::Int => { let c = self.x(k)?; Ok(one(format!("text({})", c.0))) }
            T::Real if self.js => { let c = self.x(k)?; Ok(one(format!("text({})", c.0))) }
            T::Tup(ts) if matches!(k, X::Tuple(_)) && ts.iter().all(|t| matches!(t, T::Int | T::Text)) => {
                let X::Tuple(v) = k else { unreachable!() };
                let mut p = Vec::new();
                for (i, x) in v.iter().enumerate() { if i > 0 { p.push(Pc::Say(",".into())) } p.extend(self.pieces(x, false)?) }
                self.glue(p)
            }
            T::Tup(ts) if ts.iter().all(|t| matches!(t, T::Int | T::Text)) => { let c = self.x(k)?; Ok(one(format!("join({}, \",\")", c.0))) }
            _ => no("a dictionary key that isn't a text or a whole number"),
        }
    }
    pub fn place(&mut self, t: &X) -> Rr<C> {
        if let X::At(a, i) = t {
            let ty = self.plain_t(a);
            if let (T::Dict(..), true) = (&ty, true) { let (d, k) = (self.x(a)?, self.key(i)?); return Ok(one(format!("{}[{}]", hug(&d, 9), k.0))) }
        }
        self.x(t)
    }
    pub fn none_for(&mut self, t: &T) -> Rr<C> {
        match t {
            T::Maybe(k) => match &**k {
                T::Obj(_) => Ok(one("nothing")),
                T::Rec(_) => no("something that may be nothing, but isn't one of the program's own classes"),
                T::Text => { self.worth("Lakerek has no empty value for texts, so None is \"\" here"); Ok(one("\"\"")) }
                T::List(_) => { self.worth("Lakerek has no empty value for lists, so None is [] here"); Ok(one("[]")) }
                T::Dict(..) => { self.worth("Lakerek has no empty value for dictionaries, so None is {} here"); Ok(one("{}")) }
                T::Bool => no("yes, no or nothing: Lakerek only has yes and no"),
                _ => no("a number that may be nothing: in Lakerek a number always is a number"),
            },
            T::Obj(_) => Ok(one("nothing")),
            _ => no("an empty value (None or null) here"),
        }
    }
    // the value, when it's known what kind it has to be
    pub fn want(&mut self, e: &X, t: &T) -> Rr<C> {
        let plain = match t { T::Maybe(t) => &**t, t => t };
        if reads_json(e) { return self.from_json(e, plain) }
        match (e, plain) {
            (X::None, _) => self.none_for(t),
            (X::Dict(d), T::Dict(k, x)) => {
                let mut o = Vec::new();
                for (a, c) in d {
                    if matches!(a, X::Spread(_)) { return no("`...` or `**` inside { }") }
                    let a = match a { X::Str(s) => lit(s)?, a if num(k) || **k == T::Text => { let Some(n) = whole(a) else { return no("a dictionary whose keys are worked out") }; one(format!("\"{}\"", n)) } a if matches!(a, X::Tuple(_)) => { let c = self.key(a)?; if c.0.contains('{') || c.1 < 9 { return no("a dictionary whose keys are worked out") } c } _ => return no("a dictionary whose keys aren't texts") };
                    let c = self.want(c, x)?;
                    o.push(format!("{}: {}", a.0, c.0));
                }
                Ok(one(format!("{{{}}}", o.join(", "))))
            }
            (X::Dict(d), T::Obj(k)) => {
                let a: Vec<(Option<String>, X)> = d.iter().map(|(a, x)| (match a { X::Str(s) => Some(s.clone()), _ => None }, x.clone())).collect();
                if a.iter().any(|a| a.0.is_none()) { return no("`...` or `**` inside { }") }
                self.born_code(*k, &a)
            }
            (X::Dict(d), T::Rec(f)) => {
                let mut o = Vec::new();
                for (a, x) in d {
                    let X::Str(n) = a else { return no("`...` or `**` inside { }") };
                    let ft = f.iter().find(|f| f.0 == *n).map_or(T::Unk, |f| f.1.clone());
                    if ft == T::Mix { return no(format!("`{}` holds more than one kind of value", n)) }
                    let c = self.want(x, &ft)?;
                    o.push(format!("{}: {}", self.part_name(n), c.0));
                }
                for (n, _) in f { if !d.iter().any(|(a, _)| *a == X::Str(n.clone())) { return no(format!("a list or name where only some have `{}`", n)) } }
                Ok(one(format!("{{{}}}", o.join(", "))))
            }
            (X::List(l), T::List(k)) if l.iter().all(|x| !matches!(x, X::Spread(_))) => { let c: Rr<Vec<String>> = l.iter().map(|x| self.want(x, k).map(|c| c.0)).collect(); Ok(one(format!("[{}]", c?.join(", ")))) }
            (X::If(c, x, y), _) => { let c = self.cond(c)?; let (x, y) = (self.want(x, t)?, self.want(y, t)?); Ok((format!("if {} then {} else {}", c.0, hug(&x, 1), y.0), 0)) }
            (X::Or(l), _) if l.len() == 2 => self.or_value(&l[0], &l[1], t),
            _ => self.x(e),
        }
    }
    // JSON.parse(text)  when it's known what comes out
    fn from_json(&mut self, e: &X, t: &T) -> Rr<C> {
        let X::Call(f, a) = e else { return no("JSON") };
        let X::Dot(o, m) = &**f else { return no("JSON") };
        let (many, c) = match t { T::List(t) => match **t { T::Obj(c) => (true, c), _ => return no("reading JSON that isn't a list of things") }, T::Obj(c) => (false, *c), _ => return no("reading JSON when I can't tell what's in it. Make a thing for it, and use:  read_things(that_thing, words)") };
        for (f, _) in &self.classes[c].fields { if self.part_name(f) != *f { return no(format!("JSON with a part called `{}`, which is a word of Lakerek", f)) } }
        let text = if m == "json" { self.x(o)? } else {
            let x = &a.first().ok_or("JSON from nothing")?.1;
            match x {
                X::Var(n) if self.files.contains_key(n) => { let p = self.files[n].0.clone(); one(format!("load({})", p)) }
                X::Call(g, p) if word(g) == "open" && m == "load" => { let p = self.x(&p[0].1)?; one(format!("load({})", p.0)) }
                x => self.x(x)?,
            }
        };
        Ok(one(format!("{}({}, {})", if many { "read_things" } else { "read_thing" }, self.fun_name(&self.classes[c].c.name), text.0)))
    }
    // name || "nobody"
    fn or_value(&mut self, a: &X, c: &X, t: &T) -> Rr<C> {
        if self.ty(a) == T::Bool { return self.truth(&X::Or(vec![a.clone(), c.clone()]), true) }
        let look = match a { X::At(d, k) if self.js && matches!(self.plain_t(d), T::Dict(..)) => Some((d.clone(), (**k).clone())), X::Call(f, x) => match &**f { X::Dot(d, m) if m == "get" && x.len() == 1 && matches!(self.plain_t(d), T::Dict(..)) => Some((d.clone(), x[0].1.clone())), _ => None }, _ => None };
        let at = self.plain_t(a);
        let r = self.want(c, t)?;
        if let Some((d, k)) = look {
            let (d, k) = (self.x(&d)?, self.key(&k)?);
            let same = match c { X::Num(n, _) => n == "0", X::Str(s) => s.is_empty(), X::List(v) => v.is_empty(), X::Dict(v) => v.is_empty(), X::Yes(y) => !y, _ => false };
            if !same && (num(&at) || at == T::Text) { self.worth("when the value there is 0 or empty, the other program takes the second one too. This only does when it's missing") }
            return Ok(one(format!("({}[{}] or {})", hug(&d, 9), k.0, r.0)));
        }
        let l = self.x(a)?;
        match at {
            T::Text => Ok(one(format!("({} or {})", l.0, hug(&r, 5)))),
            _ if !easy(&l.0) => no("`or` between values"),
            t if num(&t) => Ok((format!("if {} = 0 then {} else {}", l.0, hug(&r, 1), l.0), 0)),
            T::List(_) | T::Dict(..) if !self.js => Ok((format!("if length({}) = 0 then {} else {}", l.0, hug(&r, 1), l.0), 0)),
            T::Obj(_) => Ok((format!("if {} is nothing then {} else {}", l.0, hug(&r, 1), l.0), 0)),
            _ => no("`or` between values"),
        }
    }

    // ---- values ----
    pub fn x(&mut self, e: &X) -> Rr<C> {
        match e {
            X::Num(n, _) => { if n.parse::<f64>().map_or(false, |f| f != 0.0 && (f >= 1e16 || f < 1e-4)) { self.worth("a number this big or this small may be shown in another way here") } Ok(one(digits(n)?)) }
            X::Str(s) => lit(s),
            X::Fmt(_) => { let p = self.pieces(e, false)?; self.glue(p) }
            X::Yes(y) => Ok(one(if *y { "true" } else { "false" })),
            X::None => no("an empty value (None or null) here"),
            X::Me => Ok(one("me")),
            X::Var(n) => {
                if let Some(h) = self.over.iter().rev().find(|h| h.name == *n) {
                    if h.code == "problem" && self.caught.iter().any(|c| c.0 == *n && c.1) { self.made.notes.push((self.line, "a problem that Lakerek finds itself has other words than here".into())) }
                    if h.t == T::Mix { return no(format!("`{}` holds more than one kind of value", n)) }
                    return Ok(match h.off { 0 => (h.code.clone(), if easy(&h.code) || h.code.ends_with([')', ']']) && !h.code.starts_with('(') { 9 } else { 5 }), k if k < 0 => (format!("{} - {}", h.code, -k), 5), k => (format!("{} + {}", h.code, k), 5) });
                }
                if self.files.contains_key(n) { return no(format!("the open file `{}` used like this", n)) }
                if matches!(n.as_str(), "NaN") { return no("NaN") }
                if n == "Infinity" && self.known(n).is_some() { self.worth("Lakerek has no infinity, so a very big number is used"); return Ok(one("1e300")) }
                if n == "__name__" { return no("`__name__` here") }
                let here = self.funs[self.home(n)].locals.contains(n);
                if !here {
                    if self.fun_at.contains_key(n) { return no(format!("the function `{}` used like a value", n)) }
                    if self.class_at.contains_key(n) { return no(format!("the class `{}` used like a value", n)) }
                    return match self.known(n) { Some((m, w)) if !m.is_empty() => self.constant(&m, &w), _ => no(format!("I don't know what `{}` is", n)) };
                }
                match self.var_t(n) { T::Mix => no(format!("`{}` holds more than one kind of value, and in Lakerek a name keeps one kind", n)), T::Fn => no(format!("the function in `{}`", n)), _ => Ok(one(self.name(n))) }
            }
            X::List(l) | X::Tuple(l) => {
                if l.iter().any(|x| matches!(x, X::Spread(_))) {
                    if let [X::Spread(x)] = &l[..] {
                        let c = self.list_of(x)?;
                        return Ok(if matches!(self.plain_t(x), T::List(_)) && matches!(**x, X::Var(_) | X::Dot(..) | X::At(..)) { one(format!("copy({})", c.0)) } else { c });
                    }
                    let mut o: Vec<String> = Vec::new();
                    let mut now: Vec<String> = Vec::new();
                    for x in l { match x { X::Spread(x) => { if !now.is_empty() { o.push(format!("[{}]", now.join(", "))); now.clear() } let c = self.list_of(x)?; o.push(hug(&c, 6)) } x => { let c = self.x(x)?; now.push(c.0) } } }
                    if !now.is_empty() { o.push(format!("[{}]", now.join(", "))) }
                    return Ok((o.join(" + "), 5));
                }
                if self.ty(e) == T::Mix { return no("a list with more than one kind of value") }
                let t = self.ty(e);
                let c: Rr<Vec<String>> = l.iter().map(|x| match &t { T::List(t) => self.want(x, t), _ => self.x(x) }.map(|c| c.0)).collect();
                Ok(one(format!("[{}]", c?.join(", "))))
            }
            X::Set(l) => {
                let mut o: Vec<X> = Vec::new();
                for x in l { if !o.contains(x) { o.push(x.clone()) } }
                let plain = l.iter().all(|x| matches!(x, X::Str(_) | X::Num(..)));
                let c = self.x(&X::List(o))?;
                Ok(if plain { c } else { one(format!("unique({})", c.0)) })
            }
            X::Dict(_) => {
                let t = self.ty(e);
                if t == T::Mix { return no("a dictionary with more than one kind of value") }
                self.want(e, &t)
            }
            X::Un("not", x) => self.truth(x, false),
            X::Un("-", x) => { if let X::Num(n, _) = &**x { return Ok((format!("-{}", digits(n)?), 7)) } let c = self.x(x)?; Ok((format!("-{}", hug(&c, 7)), 7)) }
            X::Un("+", x) => { if num(&self.ty(x)) { self.x(x) } else { self.call(&v("Number"), &[(None, (**x).clone())]) } }
            X::Un(..) => no("this sign in front of a value"),
            X::And(_) => if self.ty(e) == T::Bool { self.truth(e, true) } else { no("`and` between values that aren't yes or no") },
            X::Or(l) if self.ty(e) == T::Bool => { let _ = l; self.truth(e, true) }
            X::Or(l) => if l.len() == 2 { let t = self.ty(e); self.or_value(&l[0], &l[1], &t) } else { no("`or` between more than two values") },
            X::If(..) => { let t = self.ty(e); if t == T::Mix { return no("this gives more than one kind of value") } self.want(e, &t) }
            X::Cmp(v, o) => self.compare(v, o),
            X::Bin(o, a, c) => self.sum(e, o, a, c),
            X::At(a, i) => self.at(a, i),
            X::Cut(a, f, t, s) => self.cut(a, f.as_deref(), t.as_deref(), s.as_deref()),
            X::Each(k, out, val, rounds) => { if val.is_some() { return no("a dictionary made in one line") } self.each(*k, out, rounds) }
            X::Fun(..) => no("a function used like a value"),
            X::Rx(..) => no("a pattern (regular expression)"),
            X::Put(..) => no("giving a name a value in the middle of a line"),
            X::Spread(_) => no("`...` here"),
            X::Dot(a, f) if matches!(&**a, X::Var(n) if self.enums.contains_key(n)) => Ok(one(format!("{}.{}", self.fun_name(word(a)), self.part_name(f)))),
            X::Dot(a, f) => self.dot(a, f),
            X::New(f, a) | X::Call(f, a) => self.call(f, a),
        }
    }
    fn constant(&mut self, m: &str, w: &str) -> Rr<C> {
        match (m, w) {
            ("math", "pi") | ("Math", "PI") => Ok(one("pi")),
            ("math", "e") | ("Math", "E") => Ok(one("exp(1)")),
            ("math", "inf") | ("Number", "POSITIVE_INFINITY" | "MAX_VALUE" | "MAX_SAFE_INTEGER") => { self.worth("Lakerek has no infinity, so a very big number is used"); Ok(one("1e300")) }
            ("Number", "NEGATIVE_INFINITY" | "MIN_SAFE_INTEGER") => { self.worth("Lakerek has no infinity, so a very big number is used"); Ok(("-1e300".into(), 7)) }
            ("string", "ascii_lowercase") => lit("abcdefghijklmnopqrstuvwxyz"),
            ("string", "ascii_uppercase") => lit("ABCDEFGHIJKLMNOPQRSTUVWXYZ"),
            ("string", "ascii_letters") => lit("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ"),
            ("string", "digits") => lit("0123456789"),
            ("os", "linesep") => Ok(one("newline")),
            ("process.env", n) => Ok(one(format!("env(\"{}\")", n))),
            _ => no(format!("Lakerek has no `{}.{}`", m, w)),
        }
    }
    fn dot(&mut self, a: &X, f: &str) -> Rr<C> {
        if let Some(m) = self.module(a).map(|m| m.to_string()) { return self.constant(&m, f) }
        if let X::Var(n) = a { if self.over.iter().any(|h| h.name == *n && h.code == "problem") { return match f { "message" => self.x(a), "name" => Ok(one("problem_kind()")), _ => no(format!("`{}` of a problem", f)) } } }
        if self.js && matches!(f, "length" | "size") && !matches!(self.plain_t(a), T::Obj(_)) {
            // xs.filter(...).length
            if let X::Call(g, p) = a { if let X::Dot(l, m) = &**g { if m == "filter" && self.module(l).is_none() { if let Some((None, h)) = p.first() { return self.counted(l, h) } } } }
            if matches!(self.plain_t(a), T::Rec(_)) { return no("the `length` of a thing that isn't a list") }
            let c = self.x(a)?;
            return Ok(one(format!("length({})", c.0)));
        }
        let t = self.plain_t(a);
        if self.ty(&X::Dot(b(a.clone()), f.to_string())) == T::Mix { return no(format!("`{}` holds more than one kind of value", f)) }
        let c = self.x(a)?;
        match t {
            T::Obj(k) => {
                if let Some(p) = self.has_prop(k, f) { return Ok(one(format!("{}.{}", hug(&c, 9), p))) }
                if self.field(k, f).is_none() { return no(if self.method(k, f).is_some() { format!("the function `{}` used like a value", f) } else { format!("`{}` has no part called `{}`", self.classes[k].c.name, f) }) }
                Ok(one(format!("{}.{}", hug(&c, 9), self.part_name(f))))
            }
            T::Rec(v) => if v.iter().any(|x| x.0 == f) { Ok(one(format!("{}.{}", hug(&c, 9), self.part_name(f)))) } else { no(format!("this has no part called `{}`", f)) },
            T::Dict(..) if self.js => Ok(one(format!("{}[\"{}\"]", hug(&c, 9), f))),
            T::Unk => { self.worth(&format!("I couldn't tell what kind of thing has `{}`", f)); Ok(one(format!("{}.{}", hug(&c, 9), self.part_name(f)))) }
            _ => no(format!("I don't know `{}` here", f)),
        }
    }
    fn at(&mut self, a: &X, i: &X) -> Rr<C> {
        // sys.argv[1]
        if let X::Dot(m, f) = a {
            if f == "argv" {
                let front = match self.module(m) { Some("sys") => 0, Some("process") => 1, _ => -1 };
                if front >= 0 { return match whole(i) { Some(k) if k > front => Ok(one(format!("args()[{}]", k - front))), _ => no("the name of the program itself") } }
            }
        }
        if self.module(a) == Some("os.environ") { let c = self.x(i)?; return Ok(one(format!("env({})", c.0))) }
        let t = self.plain_t(a);
        if self.ty(&X::At(b(a.clone()), b(i.clone()))) == T::Mix { return no("this holds more than one kind of value") }
        if let (T::List(_) | T::Text, X::Call(f, x)) = (&t, i) {
            // colors[Math.floor(Math.random() * colors.length)]
            if matches!(&**f, X::Dot(m, w) if self.module(m) == Some("Math") && w == "floor") {
                if let Some((_, X::Bin(o, r, n))) = x.first() { if o == "*" && self.is_random(r) && self.is_length(n, a) { let c = self.x(a)?; return Ok(one(format!("pick({})", c.0))) } }
            }
        }
        let c = self.x(a)?;
        let l = hug(&c, 9);
        match t {
            T::Dict(..) => {
                let k = self.key(i)?;
                let c = format!("{}[{}]", l, k.0);
                Ok(one(match self.auto_of(a) { Some('i' | 'c') => format!("({} or 0)", c), Some('t') => format!("({} or \"\")", c), _ => c }))
            }
            T::Rec(_) | T::Obj(_) => match i { X::Str(k) => Ok(one(format!("{}.{}", l, self.part_name(k)))), _ => no("a thing whose part is picked by a name that's worked out") },
            T::List(_) | T::Text | T::Tup(_) => { let i = self.index(a, i)?; Ok(one(format!("{}[{}]", l, i))) }
            T::Unk if num(&self.ty(i)) => { let i = self.index(a, i)?; Ok(one(format!("{}[{}]", l, i))) }
            T::Unk => no("I can't tell if this is a list or a dictionary"),
            _ => no("I can't tell what this takes something from"),
        }
    }
    fn cut(&mut self, a: &X, f: Option<&X>, t: Option<&X>, s: Option<&X>) -> Rr<C> {
        if let X::Dot(m, n) = a { if n == "argv" && t.is_none() && s.is_none() { if let (Some("sys"), Some(1)) | (Some("process"), Some(2)) = (self.module(m), f.and_then(whole)) { return Ok(one("args()")) } } }
        let ty = self.plain_t(a);
        if !matches!(ty, T::List(_) | T::Text | T::Tup(_) | T::Unk) { return no("I can't tell what this takes a part of") }
        let c = self.x(a)?;
        let l = hug(&c, 9);
        match s.map(|s| whole(s).unwrap_or(0)) {
            None | Some(1) => {}
            Some(-1) if f.is_none() && t.is_none() => return Ok(one(if ty == T::Text { format!("backwards({})", c.0) } else { format!("flipped({})", c.0) })),
            Some(k) if k > 1 && matches!(ty, T::List(_)) && f.map_or(true, |f| whole(f).map_or(false, |f| f >= 0)) && t.is_none() => {
                let f = f.and_then(whole).unwrap_or(0);
                let from = if f == 0 { c.0.clone() } else { format!("{}[{} to end]", l, f) };
                return Ok(one(format!("only({}, count % {} = 0)", from, k)));
            }
            _ => return no("a part of a list with steps"),
        }
        if f.is_none() && t.is_none() { return Ok(if ty == T::Text { c } else { one(format!("copy({})", c.0)) }) }
        let from = match f { None => "0".to_string(), Some(f) => match whole(f) { Some(k) if k < 0 => k.to_string(), _ => { if let X::Un("-", k) = f { let c = self.x(k)?; format!("length({}) - {}", l, hug(&c, 6)) } else { self.plus(f, 0)? } } } };
        // names[1:3]  is  part(names, 1, 3) : both stop just before the last number
        if let (Some(t), false) = (t, from.starts_with('-')) { if whole(t).map_or(!matches!(t, X::Un("-", _)), |k| k >= 0) { let to = self.plus(t, 0)?; self.under_zero(f, Some(t)); return Ok(one(format!("part({}, {}, {})", l, from, to))) } }
        let to = match t { None => "end".to_string(), Some(t) => match whole(t) { Some(k) if k < 0 => (k - 1).to_string(), _ => { if let X::Un("-", _) = t { return no("a part that stops at a place counted from the end") } self.plus(t, -1)? } } };
        self.under_zero(f, t);
        Ok(one(format!("{}[{} to {}]", l, from, to)))
    }
    fn under_zero(&mut self, f: Option<&X>, t: Option<&X>) {
        for x in [f, t].into_iter().flatten() { if whole(x).is_none() && !self.low(x) && matches!(x, X::Bin(o, ..) if o == "-") { self.worth("if a place here can go under 0, check this line") } }
    }
    fn compare(&mut self, v: &[X], o: &[String]) -> Rr<C> {
        if v.len() > 2 {
            let mut p = Vec::new();
            for i in 0..o.len() { let c = self.compare(&v[i..i + 2], &o[i..i + 1])?; p.push(hug(&c, 3)) }
            return Ok((p.join(" and "), 2));
        }
        let (l, r, o) = (&v[0], &v[1], o[0].as_str());
        let not = matches!(o, "!=" | "is not" | "not in");
        if *r == X::None || *l == X::None {
            let e = if *r == X::None { l } else { r };
            // map.get(key) === undefined
            let look = match e { X::At(d, k) if self.js && matches!(self.plain_t(d), T::Dict(..)) => Some((d.clone(), (**k).clone())), X::Call(f, x) => match &**f { X::Dot(d, m) if m == "get" && x.len() == 1 && matches!(self.plain_t(d), T::Dict(..)) => Some((d.clone(), x[0].1.clone())), _ => None }, _ => None };
            if let Some((d, k)) = look { let (d, k) = (self.x(&d)?, self.key(&k)?); return Ok(if not { (format!("{} has {}", d.0, k.0), 4) } else { (format!("not ({} has {})", d.0, k.0), 3) }) }
            let t = self.ty(e);
            let c = self.x(e)?;
            return match t {
                T::Maybe(t) => match *t {
                    T::Obj(_) | T::Rec(_) => Ok((format!("{} is {}nothing", c.0, if not { "not " } else { "" }), 4)),
                    T::Text => { self.worth("Lakerek has no empty value for texts, so None is \"\" here"); Ok((format!("{} {} \"\"", hug(&c, 5), if not { "!=" } else { "=" }), 4)) }
                    T::List(_) | T::Dict(..) => { self.worth("Lakerek has no empty value for lists, so None is [] here"); Ok((format!("length({}) {} 0", c.0, if not { ">" } else { "=" }), 4)) }
                    _ => no("a number that may be nothing: in Lakerek a number always is a number"),
                },
                T::Obj(_) => Ok((format!("{} is {}nothing", c.0, if not { "not " } else { "" }), 4)),
                _ => no("a check for nothing on something that always has a value"),
            };
        }
        let (tl, tr) = (self.plain_t(l), self.plain_t(r));
        if matches!(o, "in" | "not in") {
            let word = if not { "not in" } else { "in" };
            return match &tr {
                T::Dict(..) => { let (d, k) = (self.x(r)?, self.key(l)?); Ok((format!("{} {} {}", hug(&k, 5), word, hug(&d, 5)), 4)) }
                T::Rec(_) | T::Obj(_) => no("a check whether a thing has a part"),
                T::List(_) if self.js => no("`in` with a list"),
                T::Tup(_) | T::List(_) | T::Set(_) | T::Text | T::Unk => {
                    if let (T::List(t) | T::Set(t), T::Dict(..) | T::Rec(_)) = (&tr, &tl) { let _ = t; return no("looking for a dictionary in a list") }
                    let (c, k) = (self.x(r)?, self.x(l)?);
                    Ok((format!("{} {} {}", hug(&k, 5), word, hug(&c, 5)), 4))
                }
                _ => no("I can't tell what this looks in"),
            };
        }
        // s.find("x") != -1
        if let (X::Call(f, a), true) = (l, matches!(o, "==" | "!=" | ">" | ">=" | "<")) {
            if let X::Dot(s, m) = &**f {
                let gone = match (o, whole(r)) { ("==", Some(-1)) | ("<", Some(0)) => Some(true), ("!=" | ">", Some(-1)) | (">=", Some(0)) => Some(false), _ => None };
                if let (Some(gone), "find" | "indexOf") = (gone, m.as_str()) {
                    if a.len() == 1 && matches!(self.plain_t(s), T::Text | T::List(_)) && !matches!(a[0].1, X::Fun(..)) { return self.compare(&[a[0].1.clone(), (**s).clone()], &[if gone { "not in" } else { "in" }.to_string()]) }
                }
            }
        }
        if matches!(o, "==" | "!=" | "is" | "is not") {
            // done == False
            for (e, y) in [(l, r), (r, l)] { if let (X::Yes(y), T::Bool) = (y, self.ty(e)) { return self.truth(e, *y != not) } }
            let sort = |t: &T| match t { t if num(t) => 1, T::Text => 2, T::Bool => 3, T::List(_) | T::Tup(_) => 4, T::Obj(_) => 5, T::Unk => 0, T::Dict(..) | T::Rec(_) | T::Set(_) => 6, _ => 7 };
            let (a, c) = (sort(&tl), sort(&tr));
            if a == 6 || c == 6 { return no("comparing two whole dictionaries or sets") }
            if a == 7 || c == 7 { return no("I can't tell what this compares") }
            if a != 0 && c != 0 && a != c { return no("this compares two different kinds of value") }
            if self.js && a == 4 { return no("in JavaScript two lists are only equal when they're the same list") }
            let (a, c) = (self.x(l)?, self.x(r)?);
            return Ok((format!("{} {} {}", hug(&a, 5), if not { "!=" } else { "=" }, hug(&c, 5)), 4));
        }
        if let T::Obj(k) = &tl { if self.method(*k, "__lt__").is_none() { return no("comparing two things") } }
        if matches!(tl, T::Bool | T::Dict(..) | T::Set(_) | T::List(_) | T::Tup(_) | T::Mix) || (tl == T::Text) != (tr == T::Text) && tl != T::Unk && tr != T::Unk { return no("I can't tell what this compares") }
        let (a, c) = (self.x(l)?, self.x(r)?);
        Ok((format!("{} {} {}", hug(&a, 5), o, hug(&c, 5)), 4))
    }
    fn is_random(&self, e: &X) -> bool {
        matches!(e, X::Call(f, a) if a.is_empty() && matches!(&**f, X::Dot(m, w) if w == "random" && matches!(self.module(m), Some("Math" | "random"))))
    }
    // Math.floor(Math.random() * 6)  gives the 6
    fn dice<'a>(&self, e: &'a X) -> Option<&'a X> {
        let X::Call(f, a) = e else { return None };
        let ok = match &**f { X::Dot(m, w) => self.module(m) == Some("Math") && w == "floor", X::Var(n) => n == "int" && !self.js, _ => false };
        match a.first() { Some((_, X::Bin(o, r, n))) if ok && o == "*" => if self.is_random(r) { Some(n) } else if self.is_random(n) { Some(r) } else { None }, _ => None }
    }
    fn sum(&mut self, e: &X, o: &str, a: &X, c: &X) -> Rr<C> {
        let (ta, tc) = (self.plain_t(a), self.plain_t(c));
        if o == "+" && (ta == T::Text || tc == T::Text) || o == "%" && ta == T::Text && !self.js {
            let p = if o == "+" && self.js { let mut p = self.in_text(a)?; p.extend(self.in_text(c)?); p } else { self.pieces(e, false)? };
            return self.glue(p);
        }
        // Math.floor(Math.random() * 6) + 1
        if o == "+" { if let (Some(n), Some(k)) = (self.dice(a).cloned(), whole(c)) { let t = self.plus(&n, k - 1)?; return Ok(one(format!("random({}, {})", k, t))) } }
        if matches!(ta, T::Mix) || matches!(tc, T::Mix) { return no("a sum with a name that holds more than one kind of value") }
        if self.js && o != "+" && o != "??" && (ta == T::Text || tc == T::Text) { return no("a sum with a text. Turn it into a number first, with Number(...)") }
        if o == "*" {
            for (l, n) in [(a, c), (c, a)] {
                match (l, self.plain_t(l)) {
                    (_, T::Text) => { let (l, n) = (self.x(l)?, self.x(n)?); return Ok((format!("{} * {}", hug(&l, 6), hug(&n, 7)), 6)) }
                    (X::List(v), _) => {
                        let [x] = &v[..] else { return no("a list with more things in it, times a number") };
                        if !matches!(self.ty(x), T::Text | T::Bool | T::Int | T::Float | T::Real) { return no("in Python this makes one list that's in there many times, which is usually a mistake") }
                        let (n, x) = (self.x(n)?, self.x(x)?);
                        return Ok(one(format!("fill({}, {})", n.0, x.0)));
                    }
                    (_, T::List(_)) => return no("a list times a number"),
                    _ => {}
                }
            }
        }
        if let (T::Set(_), T::Set(_)) = (&ta, &tc) {
            let (l, r) = (self.x(a)?, self.x(c)?);
            return Ok(one(match o { "|" => format!("unique({} + {})", hug(&l, 5), hug(&r, 6)), "&" => format!("only({}, item in {})", l.0, r.0), "-" => format!("only({}, item not in {})", l.0, r.0), _ => return no("this sign between sets") }));
        }
        if let (T::Obj(k), Some(m)) = (&ta, match o { "+" => Some("__add__"), "-" => Some("__sub__"), "*" => Some("__mul__"), "/" => Some("__truediv__"), _ => None }) {
            if self.method(*k, m).is_none() { return no("a sum with things") }
        } else if matches!(ta, T::List(_) | T::Tup(_)) {
            if o != "+" { return no("this sign between lists") }
            if self.ty(e) == T::Mix { return no("a list with more than one kind of value") }
        } else {
            if o == "+" && ta == T::Unk && tc == T::Unk { self.worth("I couldn't tell if this adds numbers or texts") }
            for t in [&ta, &tc] { if !num(t) && *t != T::Unk && !(self.js && o == "??") { return no("a sum with something that isn't a number") } }
        }
        if matches!(o, "+" | "-") && whole(c).is_some() && ta != T::Text && !matches!(ta, T::Obj(_)) { let k = whole(c).unwrap(); let t = self.plus(a, if o == "+" { k } else { -k })?; let p = if t.contains(' ') { 5 } else { 9 }; return Ok((t, p)) }
        // 0.1 + 0.2
        let point = |t: &T, x: &X| matches!(t, T::Float | T::Real) && (!self.js || self.has_points) || matches!(x, X::Num(n, _) if n.contains('.'));
        if matches!(o, "+" | "-" | "*") && !self.point_said && (point(&ta, a) || point(&tc, c)) {
            self.point_said = true;
            self.worth("sums with decimals are shown a little neater here: 0.1 + 0.2 shows 0.3, not 0.30000000000000004. The sum itself is the same");
        }
        let (l, r) = (self.x(a)?, self.x(c)?);
        Ok(match o {
            "+" | "-" => (format!("{} {} {}", hug(&l, 5), o, hug(&r, 6)), 5),
            "*" | "/" | "//" => (format!("{} {} {}", hug(&l, 6), o, hug(&r, 7)), 6),
            "%" if self.js || self.low(a) && self.low(c) || matches!(whole(c), Some(k) if k > 0) && self.low(a) => (format!("{} % {}", hug(&l, 6), hug(&r, 7)), 6),
            "%" => one(format!("modulo({}, {})", l.0, r.0)),
            "**" if whole(c) == Some(2) && easy(&l.0) => (format!("{0} * {0}", l.0), 6),
            "**" => one(format!("power({}, {})", l.0, r.0)),
            "&" if whole(c) == Some(1) && self.low(a) => (format!("{} % 2", hug(&l, 6)), 6),
            "??" => {
                // only when it can be missing:  counts[word] ?? 0
                let may = matches!(a, X::At(..)) || matches!(a, X::Call(f, _) if matches!(&**f, X::Dot(_, m) if m == "get" || m == "find")) || matches!(a, X::Dot(o, _) if self.module(o).is_some() || matches!(self.plain_t(o), T::Dict(..)));
                if !may && !matches!(self.ty(a), T::Maybe(_)) { return no("`??` on something that always has a value here") }
                if num(&ta) && !matches!(a, X::At(..) | X::Call(..) | X::Dot(..)) { return no("`??` on a number") }
                if ta == T::Text { self.worth("an empty text counts as nothing here, and `??` only takes null and undefined") }
                let t = self.ty(e);
                return self.or_value(a, c, &t);
            }
            _ => return no(format!("the sign `{}`", o)),
        })
    }

    // ---- lists made from lists ----
    // a function that's given to map, filter, sorted: its input names and what it gives
    fn small(&mut self, f: &X, names: usize) -> Rr<(Vec<String>, X)> {
        let it: Vec<String> = (0..names).map(|k| format!("\u{3}{}", k)).collect();
        let me = |k: usize| (None, v(&it[k]));
        Ok(match f {
            X::Fun(p, body) => {
                let p2: Vec<String> = p.iter().map(|p| p.name.clone()).collect();
                match &**body {
                    Body::One(x) => (p2, x.clone()),
                    Body::Many(l) => match l.iter().filter(|s| !matches!(s.d, D::Own(_) | D::Pass)).collect::<Vec<_>>()[..] { [S { d: D::Give(Some(x)), .. }] => (p2, x.clone()), _ => return no("a small function with more lines") },
                }
            }
            X::Var(n) if matches!(n.as_str(), "str" | "int" | "float" | "len" | "abs" | "ord" | "chr" | "String" | "Number" | "parseFloat" | "parseInt" | "Boolean") || self.fun_at.contains_key(n) => {
                let many = self.fun_at.get(n).map_or(1, |k| self.funs[*k].f.inputs.len()).min(names).max(1);
                (it.clone(), X::Call(b(f.clone()), (0..many).map(me).collect()))
            }
            X::Dot(o, m) if is_var(o, "str") && !self.js => (it.clone(), X::Call(b(X::Dot(b(v(&it[0])), m.clone())), vec![])),
            X::Dot(d, m) if m == "get" && matches!(self.plain_t(d), T::Dict(..)) => (it.clone(), X::At(d.clone(), b(v(&it[0])))),
            _ => return no("a function used like a value"),
        })
    }
    // map, filter and list(...) all make a list from a list
    pub fn as_each(&mut self, e: &X) -> X {
        let made = (|| -> Rr<Option<X>> {
            let X::Call(f, a) = e else { return Ok(None) };
            let (how, f, l) = match &**f {
                X::Var(n) if self.known(n).is_some() => match (n.as_str(), a.as_slice()) {
                    ("map" | "filter", [(None, f), (None, l)]) if !self.js => (n.clone(), f.clone(), l.clone()),
                    ("list" | "tuple", [(None, x)]) => { let x = self.as_each(x); return Ok(matches!(&x, X::Each('l' | 'g', ..)).then_some(x)) }
                    _ => return Ok(None),
                },
                X::Dot(l, m) if self.module(l).is_none() && self.js && matches!(m.as_str(), "map" | "filter") && !a.is_empty() && !matches!(self.plain_t(l), T::Obj(_)) => (m.clone(), a[0].1.clone(), (**l).clone()),
                X::Dot(m, w) if self.module(m) == Some("Array") && w == "from" && a.len() == 2 => {
                    let (p, out) = self.small(&a[1].1, 2)?;
                    if let X::Dict(d) = &a[0].1 {
                        let Some((_, n)) = d.iter().find(|d| d.0 == X::Str("length".into())) else { return Ok(None) };
                        let i = p.get(1).cloned().unwrap_or("\u{3}n".into());
                        return Ok(Some(X::Each('l', b(out), None, vec![(v(&i), X::Call(b(v("range")), vec![(None, n.clone())]), vec![])])));
                    }
                    ("map".into(), a[1].1.clone(), a[0].1.clone())
                }
                _ => return Ok(None),
            };
            let (p, out) = self.small(&f, 1)?;
            let t = v(p.first().map_or("\u{3}n", |p| p.as_str()));
            // xs.map((x, i) => ...)
            let (t, l) = match p.get(1) { Some(i) => (X::Tuple(vec![v(i), t.clone()]), X::Call(b(v("enumerate")), vec![(None, l)])), None => (t, l) };
            Ok(Some(match how.as_str() { "map" => X::Each('l', b(out), None, vec![(t, l, vec![])]), _ => { if p.len() > 1 { return Ok(None) } X::Each('l', b(t.clone()), None, vec![(t, l, vec![out])]) } }))
        })();
        match made { Ok(Some(x)) => self.apart(x), _ => match e { X::Each(..) => self.apart(e.clone()), e => e.clone() } }
    }
    // pair => pair[0] + pair[1]   is   for a, b in pairs
    fn apart(&mut self, e: X) -> X {
        let X::Each(k, out, val, mut r) = e else { return e };
        if r.len() == 1 {
            if let X::Var(n) = r[0].0.clone() {
                let t = self.ty(&r[0].1);
                let two = match self.elem(&t) { T::Tup(v) => v.len(), _ => 0 };
                let mut ok = two > 0;
                {
                    let mut all: Vec<&X> = vec![&out];
                    if let Some(v) = &val { all.push(v) }
                    all.extend(r[0].2.iter());
                    let (mut n1, mut n2) = (0, 0);
                    for x in all { look_x(x, &mut |x| match x { X::Var(m) if *m == n => n1 += 1, X::At(a, i) if is_var(a, &n) && matches!(whole(i), Some(k) if k >= 0 && (k as usize) < two) => n2 += 1, _ => {} }) }
                    ok &= n1 == n2 && n1 > 0;
                }
                if ok {
                    let name = |k: usize| format!("{}\u{3}{}", n, k);
                    let swap = |x: &X| match x { X::At(a, i) if is_var(a, &n) => whole(i).map(|k| v(&name(k as usize))), _ => None };
                    let c: Vec<X> = r[0].2.iter().map(|x| swap_x(x, &swap)).collect();
                    r[0] = (X::Tuple((0..two).map(|k| v(&name(k))).collect()), r[0].1.clone(), c);
                    return X::Each(k, b(swap_x(&out, &swap)), val.map(|x| b(swap_x(&x, &swap))), r);
                }
            }
        }
        X::Each(k, out, val, r)
    }
    // sets up the names for one thing at a time, and gives the list
    fn rounds(&mut self, t: &X, l: &X, all: &[&X], filter: bool) -> Rr<String> {
        for h in &self.over { if (h.code.starts_with("item") || h.code.starts_with("count") || h.code.contains("[item]") || h.code.contains("(item)")) && all.iter().any(|x| uses(x, &h.name)) { return no("a list made inside another one") } }
        let from = self.over.len();
        let lt = self.ty(l);
        let et = self.elem(&lt);
        let low = self.low(l);
        let it = |n: &str, t: T, code: &str, off: i64, low: bool| Here { name: n.to_string(), t, code: code.to_string(), off, low };
        let int = if self.js { T::Real } else { T::Int };
        if let X::Call(f, a) = l {
            if let X::Var(n) = &**f {
                if self.known(n).is_some() {
                    match (n.as_str(), t) {
                        ("range", X::Var(i)) if a.len() < 4 => {
                            if a.len() == 3 { let c = self.numbers(a)?; self.over.push(it(i, int, "item", 0, low)); return Ok(c) }
                            let (x, z) = if a.len() == 1 { (X::Num("0".into(), false), a[0].1.clone()) } else { (a[0].1.clone(), a[1].1.clone()) };
                            let start = whole(&x);
                            let mut places = 0;
                            let mut n = 0;
                            for e in all { look_x(e, &mut |x| match x { X::Var(m) if m == i => n += 1, X::At(_, k) if uses(k, i) => places += 1, _ => {} }) }
                            if let (Some(s), false) = (start, filter) {
                                if s == 0 || n == 0 || places * 2 > n { let c = self.plus(&z, -s)?; self.over.push(it(i, int, "count", s, low)); return Ok(c) }
                            }
                            let c = self.numbers(a)?;
                            self.over.push(it(i, int, "item", 0, low));
                            return Ok(c);
                        }
                        ("enumerate", X::Tuple(ts)) => {
                            let [X::Var(i), X::Var(x)] = &ts[..] else { return no("this way of giving names to a list") };
                            let s = match a.get(1) { Some(k) => whole(&k.1).ok_or("an `enumerate` that starts at something I can't tell")?, None => 0 };
                            let c = self.list_code(&a[0].1)?;
                            let lt = self.ty(&a[0].1);
                            let c = if lt == T::Text { format!("letters_of({})", c) } else { c };
                            let et = self.elem(&lt);
                            self.over.push(it(i, int, "count", s, true));
                            self.over.push(it(x, et, "item", 0, low));
                            return Ok(c);
                        }
                        ("zip", X::Tuple(ts)) if !filter && ts.len() == a.len() => {
                            let mut c = Vec::new();
                            for (t, x) in ts.iter().zip(a) {
                                let X::Var(t) = t else { return no("this way of giving names to a list") };
                                let l = self.x(&x.1)?;
                                let lt = self.ty(&x.1);
                                let et = self.elem(&lt);
                                let l = hug(&l, 9);
                                c.push((it(t, et, &format!("{}[count]", l), 0, low), l));
                            }
                            let many = c[1..].iter().fold(format!("length({})", c[0].1), |a, c| format!("min({}, length({}))", a, c.1));
                            self.over.extend(c.into_iter().map(|c| c.0));
                            return Ok(many);
                        }
                        _ => {}
                    }
                }
            }
        }
        // the pairs of a dictionary
        let pairs = match l {
            X::Call(f, a) => match &**f { X::Dot(o, m) if a.is_empty() && (m == "items" || m == "entries") && matches!(self.plain_t(o), T::Dict(..)) => Some((**o).clone()), X::Dot(o, m) if m == "entries" && self.module(o) == Some("Object") => Some(a[0].1.clone()), _ => None },
            _ if self.js && matches!(self.plain_t(l), T::Dict(..)) => Some(l.clone()),
            _ => None,
        };
        if let (Some(d), X::Tuple(ts)) = (&pairs, t) {
            let [X::Var(k), X::Var(x)] = &ts[..] else { return no("this way of giving names to a list") };
            let T::Dict(kt, vt) = self.plain_t(d) else { return no("this way of going through a dictionary") };
            let c = self.x(d)?;
            if !easy(&c.0) { return no("going through a dictionary that's made on the same line") }
            self.over.push(it(k, (*kt).clone(), if num(&kt) { "number(item)" } else { "item" }, 0, true));
            self.over.push(it(x, *vt, &format!("{}[item]", c.0), 0, low));
            return Ok(format!("keys({})", c.0));
        }
        let mut c = self.list_code(l)?;
        if lt == T::Text { c = format!("letters_of({})", c) }
        match t {
            X::Var(n) => { let numeric = matches!(&lt, T::Dict(k, _) if num(k)); self.over.push(it(n, et, if numeric { "number(item)" } else { "item" }, 0, low)) }
            X::Tuple(ts) => for (i, x) in ts.iter().enumerate() {
                let X::Var(n) = x else { self.over.truncate(from); return no("this way of giving names to a list") };
                let t = match &et { T::Tup(v) if v.len() == ts.len() => v[i].clone(), t => self.elem(t) };
                self.over.push(it(n, t, &format!("item[{}]", i + 1), 0, low));
            },
            _ => return no("this way of giving names to a list"),
        }
        Ok(c)
    }
    fn numbers(&mut self, a: Args) -> Rr<String> {
        let (x, z) = if a.len() == 1 { (X::Num("0".into(), false), a[0].1.clone()) } else { (a[0].1.clone(), a[1].1.clone()) };
        if a.len() == 3 {
            let k = whole(&a[2].1).filter(|k| *k != 0).ok_or("steps that aren't a plain number")?;
            if k == -1 { let (x, z) = (self.plus(&z, 1)?, self.plus(&x, 0)?); return Ok(format!("flipped(numbers_between({}, {}))", x, z)) }
            if k < 1 { return no("a list of numbers that goes down in steps") }
            let (x, z) = (self.plus(&x, 0)?, self.plus(&z, -1)?);
            return Ok(if k == 1 { format!("numbers_between({}, {})", x, z) } else { format!("only(numbers_between({}, {}), count % {} = 0)", x, z, k) });
        }
        let (x, z) = (self.plus(&x, 0)?, self.plus(&z, -1)?);
        Ok(format!("numbers_between({}, {})", x, z))
    }
    fn each(&mut self, kind: char, out: &X, rounds: &[(X, X, Vec<X>)]) -> Rr<C> {
        if rounds.len() != 1 { return no("a list made with two loops in one line") }
        let X::Each(_, out, _, rounds) = self.apart(X::Each(kind, b(out.clone()), None, rounds.to_vec())) else { unreachable!() };
        let (t, l, conds) = &rounds[0];
        let from = self.over.len();
        let r = (|| -> Rr<C> {
            let mut all: Vec<&X> = vec![&out];
            all.extend(conds.iter());
            let mut c = self.rounds(t, l, &all, !conds.is_empty())?;
            let plain = *t == *out;
            if !conds.is_empty() {
                let w: Rr<Vec<String>> = conds.iter().map(|x| { let c = self.cond(x)?; Ok(if conds.len() > 1 { hug(&c, 3) } else { c.0 }) }).collect();
                c = format!("only({}, {})", c, w?.join(" and "));
                if self.over[from..].iter().any(|h| h.code == "count" && uses(&out, &h.name)) { return no("a place in the list and a check on one line") }
            }
            if plain && self.over.len() == from + 1 && self.over[from].code == "item" { return Ok(one(if conds.is_empty() && easy(&c) && kind != 'g' { format!("copy({})", c) } else { c })) }
            if matches!(t, X::Tuple(_)) && plain && conds.is_empty() && self.over[from].code.starts_with("item[") { return Ok(one(format!("copy({})", c))) }
            if matches!(t, X::Tuple(_)) && plain && self.over[from].code.starts_with("item[") { return Ok(one(c)) }
            let t = self.ty(&out);
            if t == T::Mix { return no("a list with more than one kind of value") }
            let o = self.want(&out, &t)?;
            Ok(one(format!("each({}, {})", c, o.0)))
        })();
        self.over.truncate(from);
        let r = r?;
        Ok(if kind == 's' { one(format!("unique({})", r.0)) } else { r })
    }
    // the list, and one value worked out for each thing in it
    fn over_list(&mut self, l: &X, f: &X, yes: bool) -> Rr<(String, C)> {
        let (p, out) = self.small(f, 1)?;
        let t = v(p.first().map_or("\u{3}n", |p| p.as_str()));
        let (t, l) = match p.get(1) { Some(i) if uses(&out, i) => (X::Tuple(vec![v(i), t]), X::Call(b(v("enumerate")), vec![(None, l.clone())])), _ => (t, l.clone()) };
        let X::Each(_, out, _, r) = self.apart(X::Each('l', b(out), None, vec![(t, l, vec![])])) else { unreachable!() };
        let from = self.over.len();
        let c = self.rounds(&r[0].0, &r[0].1, &[&out], true);
        let o = if yes { self.cond(&out) } else { self.x(&out) };
        self.over.truncate(from);
        Ok((c?, o?))
    }
    fn counted(&mut self, l: &X, f: &X) -> Rr<C> {
        let (l, c) = self.over_list(l, f, true)?;
        Ok(one(format!("count({}, {})", l, c.0)))
    }
    // anything that can be gone through, as a list
    fn list_of(&mut self, x: &X) -> Rr<C> {
        let t = self.plain_t(x);
        if let X::Call(f, a) = x {
            if let X::Dot(d, m) = &**f {
                if a.is_empty() && matches!(m.as_str(), "items" | "entries") && matches!(self.plain_t(d), T::Dict(..)) || self.module(d) == Some("Object") && m == "entries" { return self.x(x) }
            }
        }
        match t {
            T::Text => { let c = self.x(x)?; Ok(one(format!("letters_of({})", c.0))) }
            T::Dict(..) if self.js => self.x(&X::Call(b(X::Dot(b(x.clone()), "entries".into())), vec![])),
            T::Dict(k, _) => { let c = self.x(x)?; Ok(one(if num(&k) { format!("each(keys({}), number(item))", c.0) } else { format!("keys({})", c.0) })) }
            _ => self.x(x),
        }
    }
    // sorted(names, key=len, reverse=True)
    fn in_order(&mut self, l: &X, key: Option<&X>, down: bool) -> Rr<C> {
        let t = self.ty(l);
        let e = self.elem(&t);
        let c = self.list_of(l)?.0;
        let Some(key) = key else {
            return match e {
                e if num(&e) || e == T::Text => Ok(one(if down { format!("flipped(sorted({}))", c) } else { format!("sorted({})", c) })),
                T::Tup(ts) if ts.iter().all(|t| num(t) || *t == T::Text) => { let mut c = c; if down { return no("sorting rows down") } for i in (0..ts.len()).rev() { c = format!("sorted({}, item[{}])", c, i + 1) } Ok(one(c)) }
                T::Bool | T::Unk => no("I can't tell what this sorts"),
                _ => no("sorting things without saying by what"),
            };
        };
        let c = self.one_item(c)?;
        let (p, out) = self.small(key, 1)?;
        let name = p[0].clone();
        let keys = match &out { X::Tuple(v) => v.clone(), x => vec![x.clone()] };
        let pairs = matches!(l, X::Call(f, _) if matches!(&**f, X::Dot(_, m) if m == "items" || m == "entries"));
        // the pairs of a dictionary: sort the keys, and make the pairs after
        let (mut c, tail) = if pairs { match l { X::Call(f, a) => { let X::Dot(d, _) = &**f else { unreachable!() }; let d = if self.module(d).is_some() { &a[0].1 } else { &**d }; if matches!(self.plain_t(d), T::Dict(k, _) if num(&k)) { return no("sorting a dictionary with numbers as keys") } let d = self.x(d)?.0; if !easy(&d) { return no("sorting a dictionary that's made on the same line") } (format!("keys({})", d), Some(d)) } _ => unreachable!() } } else { (c, None) };
        for h in &self.over { if h.code.starts_with("item") && uses(&out, &h.name) { return no("a list made inside another one") } }
        for k in keys.iter().rev() {
            let (k, minus) = match k { X::Un("-", x) => (&**x, true), x => (x, false) };
            let from = self.over.len();
            self.over.push(Here { name: name.clone(), t: e.clone(), code: "item".into(), off: 0, low: false });
            let k2 = if let Some(d) = &tail {
                let T::Tup(ts) = &e else { return no("this way of sorting") };
                self.over.push(Here { name: "\u{3}k".into(), t: ts[0].clone(), code: "item".into(), off: 0, low: true });
                self.over.push(Here { name: "\u{3}v".into(), t: ts[1].clone(), code: format!("{}[item]", d), off: 0, low: true });
                let k2 = swap_x(k, &|x| match x { X::At(a, i) if is_var(a, &name) => match whole(i) { Some(0) => Some(v("\u{3}k")), Some(1) => Some(v("\u{3}v")), _ => None }, _ => None });
                if uses(&k2, &name) { self.over.truncate(from); return no("this way of sorting") }
                k2
            } else { k.clone() };
            let kt = self.ty(&k2);
            let code = self.x(&k2);
            self.over.truncate(from);
            let code = code?;
            let down = down != minus;
            c = match kt {
                t if num(&t) => if down { format!("sorted({}, 0 - {})", c, hug(&code, 6)) } else { format!("sorted({}, {})", c, code.0) },
                T::Text if !down => format!("sorted({}, {})", c, code.0),
                T::Text => format!("flipped(sorted(flipped({}), {}))", c, code.0),
                T::Bool => format!("sorted({}, if {} then {} else {})", c, code.0, if down { 0 } else { 1 }, if down { 1 } else { 0 }),
                _ => return no("I can't tell what this sorts by"),
            };
        }
        Ok(one(match tail { Some(d) => format!("each({}, [item, {}[item]])", c, d), None => c }))
    }
    // JavaScript's  (a, b) => a.price - b.price
    fn sort_by(&mut self, l: &X, f: &X) -> Rr<C> {
        let (p, out) = self.small(f, 2)?;
        let [x, y] = &p[..] else { return no("this way of sorting") };
        // a.x - b.x || a.name.localeCompare(b.name)
        let parts = match &out { X::Or(v) => v.clone(), o => vec![o.clone()] };
        let mut keys = Vec::new();
        for o in &parts {
            let two = match o {
                X::Bin(s, a, c) if s == "-" => (a, (**c).clone()),
                X::Call(f, a) => match &**f { X::Dot(s, m) if m == "localeCompare" => { self.worth("localeCompare sorts the way a language does (a, B, c). Lakerek puts BIG letters first"); (s, a[0].1.clone()) } _ => return no("this way of sorting") },
                _ => return no("this way of sorting"),
            };
            let swap = |e: &X, from: &str| swap_x(e, &|z| is_var(z, from).then(|| v("\u{3}s")));
            let (ax, by) = (swap(two.0, x), swap(&two.1, y));
            let (ay, bx) = (swap(two.0, y), swap(&two.1, x));
            if ax == by && !uses(&ax, y) { keys.push(ax) } else if ay == bx && !uses(&ay, x) { keys.push(X::Un("-", b(ay))) } else { return no("this way of sorting") }
        }
        let par = Par { name: "\u{3}s".into(), kind: Kd::Any, ready: None, rest: 0 };
        let key = X::Fun(vec![par], Box::new(Body::One(if keys.len() == 1 { keys.remove(0) } else { X::Tuple(keys) })));
        if let X::Fun(_, k) = &key { if let Body::One(k) = &**k { if *k == v("\u{3}s") { return self.in_order(l, None, false) } if *k == X::Un("-", b(v("\u{3}s"))) { return self.in_order(l, None, true) } } }
        self.in_order(l, Some(&key), false)
    }
    // a list that nobody else has:  [...names]   text.split("")
    fn fresh<'a>(&self, l: &'a X) -> Option<X> {
        match l {
            X::List(x) => match &x[..] { [X::Spread(x)] => Some((**x).clone()), _ => Some(l.clone()) },
            X::Call(f, a) => match &**f { X::Dot(o, m) if m == "slice" && a.is_empty() => Some((**o).clone()), X::Dot(_, m) if matches!(m.as_str(), "map" | "filter" | "split" | "slice" | "concat" | "keys" | "values" | "entries" | "sort" | "reverse" | "from") => Some(l.clone()), _ => None },
            _ => None,
        }
    }

    // ---- things ----
    pub fn born_code(&mut self, c: usize, a: Args) -> Rr<C> {
        if a.iter().any(|x| matches!(x.1, X::Spread(_))) { return no("`*` or `...` in what a new thing gets") }
        if self.classes[c].problem { return no("a problem that isn't raised") }
        let ins = self.classes[c].inputs.clone();
        let name = self.fun_name(&self.classes[c].c.name);
        let mut given: Vec<(String, X)> = Vec::new();
        for (i, (n, x)) in a.iter().enumerate() {
            let p = match n { Some(n) => n.clone(), None => ins.get(i).ok_or("more values than the class takes")?.name.clone() };
            if !ins.iter().any(|i| i.name == p) { return no(format!("this class has no input called `{}`", p)) }
            given.push((p, x.clone()));
        }
        // the parts in Lakerek's order: those of the thing it's built on first
        let mut chain = vec![c];
        while let Some(b) = self.classes[*chain.last().unwrap()].base { chain.push(b) }
        if !self.classes[c].simple {
            let k = chain.iter().find_map(|c| self.classes[*c].init).ok_or("the constructor of this class is too different")?;
            let c = self.args(k, a)?;
            return Ok(one(format!("new_{}({})", name, c)));
        }
        let order: Vec<(usize, String)> = chain.iter().rev().flat_map(|b| self.classes[*b].fields.iter().map(|f| (*b, f.0.clone())).collect::<Vec<_>>()).collect();
        let make = self.classes[c].make.clone();
        let plain = self.classes[c].plain;
        let mut vals: Vec<(usize, String, String)> = Vec::new();
        for (i, (owner, f)) in order.iter().enumerate() {
            let t = self.field(c, f).unwrap_or(T::Unk);
            let from = if plain { Some(From::In(f.clone())) } else { make.iter().find(|m| m.0 == *f).map(|m| m.1.clone()) };
            let own = *owner == c;
            match from {
                Some(From::In(p)) => match given.iter().find(|g| g.0 == p) {
                    Some((_, x)) => { let c = self.want(x, &t)?; vals.push((i, f.clone(), c.0)) }
                    None => {
                        let r = ins.iter().find(|x| x.name == p).and_then(|x| x.ready.clone());
                        match r { Some(x) if !own => { let c = self.want(&x, &t)?; vals.push((i, f.clone(), c.0)) } Some(_) => {} None if matches!(t, T::Maybe(_)) => {} None => return no(format!("`{}` isn't given here", p)) }
                    }
                },
                Some(From::Fixed(x)) => {
                    let calls = matches!(x, X::Call(..) | X::New(..));
                    let of_base = self.classes[*owner].make.iter().find(|m| m.0 == *f).map(|m| m.1.clone());
                    let empty = calls && matches!(self.plain_t(&x), T::List(_) | T::Dict(..) | T::Set(_));
                    if !own && !matches!(&of_base, Some(From::Fixed(y)) if *y == x) || own && calls && !empty { let c = self.want(&x, &t)?; vals.push((i, f.clone(), c.0)) }
                }
                None => {}
            }
        }
        let text: Vec<String> = if vals.iter().enumerate().all(|(k, x)| x.0 == k) { vals.into_iter().map(|x| x.2).collect() } else { let mut k = 0; vals.into_iter().map(|x| { if x.0 == k { k += 1; x.2 } else { k = usize::MAX; format!("{} = {}", self.part_name(&x.1), x.2) } }).collect() };
        Ok(one(format!("{}({})", name, text.join(", "))))
    }
    // what a function gets, in the right order
    pub fn args(&mut self, k: usize, a: Args) -> Rr<String> {
        let ins = self.funs[k].f.inputs.clone();
        let mut o: Vec<Option<String>> = vec![None; ins.len()];
        for (i, (n, x)) in a.iter().enumerate() {
            if matches!(x, X::Spread(_)) { return no("`*` or `...` in what a function gets") }
            let at = match n { Some(n) => ins.iter().position(|p| p.name == *n), None => (i < ins.len()).then_some(i) };
            let Some(at) = at else { if self.js && n.is_none() { continue } return no("a function that gets something it doesn't ask for") };
            let t = self.funs[k].kinds.get(&ins[at].name).cloned().unwrap_or(T::Unk);
            o[at] = Some(self.want(x, &t)?.0);
        }
        let last = o.iter().rposition(|x| x.is_some()).map_or(0, |k| k + 1);
        let mut out = Vec::new();
        for (i, x) in o.iter().enumerate() {
            match x {
                Some(x) => out.push(x.clone()),
                None if i < last => { let t = self.funs[k].kinds.get(&ins[i].name).cloned().unwrap_or(T::Unk); let r = ins[i].ready.clone().ok_or("a function that doesn't get everything it needs")?; out.push(self.want(&r, &t)?.0) }
                None if ins[i].ready.is_none() => { let t = self.funs[k].kinds.get(&ins[i].name).cloned().unwrap_or(T::Unk); out.push(self.none_for(&t).map_err(|_| "a function that doesn't get everything it needs".to_string())?.0) }
                None => {}
            }
        }
        Ok(out.join(", "))
    }
    fn plain_args(&mut self, a: Args) -> Rr<Vec<C>> {
        a.iter().map(|(n, x)| if n.is_some() || matches!(x, X::Spread(_)) { no("this way of calling a function") } else { self.x(x) }).collect()
    }

    // ---- calls ----
    pub fn call(&mut self, f: &X, a: Args) -> Rr<C> {
        if let Some(w) = word(f).strip_prefix(crate::convert_web::OWN) { let c = self.say(&a[0].1)?; return Ok(one(format!("{}({})", w, c.0))) }
        if let X::Var(n) = f {
            if let Some(k) = self.fun_at.get(n).copied() { let c = self.args(k, a)?; return Ok(one(format!("{}({})", self.fun_name(n), c))) }
            if let Some(c) = self.class_at.get(n).copied() { return self.born_code(c, a) }
            let Some((m, w)) = self.known(n) else { return no(format!("the function in `{}`", n)) };
            return self.known_fun(&m, &w, a);
        }
        let X::Dot(o, m) = f else { return no("calling something that isn't a name") };
        if let Some(md) = self.module(o).map(|m| m.to_string()) { return self.known_fun(&md, m, a) }
        if let X::Call(s, _) = &**o {
            if is_var(s, "super") {
                let c = self.funs[self.cur].class.and_then(|c| self.classes[c].base).ok_or("`super` here")?;
                let Some((k, name)) = self.method_code(c, m) else { return no("`super` here") };
                let owner = self.funs[k].class.unwrap();
                let a = self.args(k, a)?;
                return Ok(one(format!("me.{}_{}({})", self.fun_name(&self.classes[owner].c.name), name, a)));
            }
            // open("a.txt").read()
            if self.known(word(s)).map_or(false, |k| k.1 == "open") && matches!(**s, X::Var(_)) {
                let X::Call(_, oa) = &**o else { unreachable!() };
                let p = self.x(&oa[0].1)?;
                return match m.as_str() { "read" => { self.worth("Lakerek leaves out the new line at the end of a file"); Ok(one(format!("load({})", p.0))) } "readlines" => { self.worth("in Python each line of a file ends with a new-line sign, in Lakerek it doesn't"); Ok(one(format!("readlines({})", p.0))) } _ => no("this way of using a file") };
            }
        }
        if let X::Var(n) = &**o {
            if let Some((p, t, _)) = self.files.get(n).cloned() {
                if !t.is_empty() { return no("this way of using a file") }
                return match m.as_str() { "read" => { self.worth("Lakerek leaves out the new line at the end of a file"); Ok(one(format!("load({})", p))) } "readlines" => { self.worth("in Python each line of a file ends with a new-line sign, in Lakerek it doesn't"); Ok(one(format!("readlines({})", p))) } _ => no("this way of using a file") };
            }
        }
        let t = self.plain_t(o);
        if let T::Obj(c) = t {
            let Some((k, name)) = self.method_code(c, m) else { return no(format!("`{}` has no function called `{}`", self.classes[c].c.name, m)) };
            if name == "text" { let c = self.x(o)?; return Ok(one(format!("text({})", c.0))) }
            let l = self.x(o)?;
            let a = self.args(k, a)?;
            return Ok(one(format!("{}.{}({})", hug(&l, 9), name, a)));
        }
        self.method_of(o, &t, m, a)
    }
    fn known_fun(&mut self, m: &str, w: &str, a: Args) -> Rr<C> {
        let first = a.iter().find(|x| x.0.is_none()).map(|x| x.1.clone());
        let named = |n: &str| a.iter().find(|x| x.0.as_deref() == Some(n)).map(|x| x.1.clone());
        let t = first.as_ref().map_or(T::Unk, |x| self.plain_t(x));
        let need = || first.clone().ok_or_else(|| format!("`{}` with nothing in it", w));
        let round_note = "a number exactly halfway, like 2.5, is rounded up here. Python takes the even one";
        match (m, w) {
            ("", "len") => {
                let x = need()?;
                if let X::Each(k, _, _, r) = &x { if *k != 's' && r.len() == 1 && !r[0].2.is_empty() { return self.count_each(&r[0].0, &r[0].1, &r[0].2) } }
                if let X::Call(f, y) = &x { if let ("list", Some((_, X::Call(g, z)))) = (word(f), y.first()) { if is_var(g, "filter") { return self.counted(&z[1].1, &z[0].1) } } }
                if matches!(&x, X::Dot(m, n) if n == "argv" && self.module(m) == Some("sys")) { return Ok(("length(args()) + 1".into(), 5)) }
                if let T::Obj(c) = t { return if self.method(c, "__len__").is_some() { let c = self.x(&x)?; Ok(one(format!("{}.how_many()", hug(&c, 9)))) } else { no("the `len` of a thing") } }
                let c = self.x(&x)?;
                Ok(one(format!("length({})", c.0)))
            }
            ("", "str" | "String") => match first { Some(x) => self.say(&x), None => lit("") },
            ("", "repr") => { let p = self.pieces(&need()?, true)?; self.glue(p) }
            ("", "int" | "parseInt") => {
                let x = need()?;
                if a.len() > 1 && whole(&a[1].1) != Some(10) { return no("a number in another counting system") }
                if let Some(n) = self.dice(&X::Call(b(v(w)), a.to_vec())).cloned() { let t = self.plus(&n, -1)?; return Ok(one(format!("random(0, {})", t))) }
                if let (T::Int, false) = (&t, self.js) { return self.x(&x) }
                if num(&t) { if let (X::Bin(o, p, q), true) = (&x, self.low(&x)) { if o == "/" { return self.x(&X::Bin("//".into(), p.clone(), q.clone())) } } let c = self.x(&x)?; return Ok(one(if self.low(&x) { format!("floor({})", c.0) } else { format!("whole_part({})", c.0) })) }
                if t == T::Bool { let c = self.x(&x)?; return Ok((format!("if {} then 1 else 0", c.0), 0)) }
                let c = self.x(&x)?;
                self.worth(if self.js { "JavaScript gives NaN when the text isn't a number, and Lakerek stops with a problem" } else { "int() only takes whole numbers, and number() takes 3.5 too" });
                Ok(one(if self.js { format!("whole_part(number({}))", c.0) } else { format!("number({})", c.0) }))
            }
            ("", "float" | "Number" | "parseFloat") => {
                let x = need()?;
                if let X::Str(s) = &x { if let "inf" | "-inf" | "infinity" = s.trim_start_matches('+') { self.worth("Lakerek has no infinity, so a very big number is used"); return Ok(if s.starts_with('-') { ("-1e300".into(), 7) } else { one("1e300") }) } }
                let c = self.x(&x)?;
                if num(&t) { return Ok(c) }
                if t == T::Bool { return Ok((format!("if {} then 1 else 0", c.0), 0)) }
                if self.js { self.worth("JavaScript gives NaN when the text isn't a number, and Lakerek stops with a problem") }
                Ok(one(format!("number({})", c.0)))
            }
            ("", "isNaN") | ("Number", "isNaN") => {
                // isNaN(Number(text))
                if let Some(X::Call(f, x)) = &first { if matches!(word(f), "Number" | "parseInt" | "parseFloat") && x.len() == 1 && self.plain_t(&x[0].1) == T::Text { let c = self.x(&x[0].1)?; return Ok((format!("not is_number({})", c.0), 3)) } }
                no("a check for NaN")
            }
            ("Number", "isInteger") => { let c = self.x(&need()?)?; Ok((format!("{} = floor({})", hug(&c, 5), c.0), 4)) }
            ("", "bool" | "Boolean") => self.truth(&need()?, true),
            ("", "abs") | ("Math", "abs") | ("math", "fabs") => { let c = self.x(&need()?)?; Ok(one(format!("abs({})", c.0))) }
            ("", "round") => {
                let c = self.x(&need()?)?;
                self.worth(round_note);
                match a.get(1) { Some(k) => { let k = self.x(&k.1)?; Ok(one(format!("round({}, {})", c.0, k.0))) } None => Ok(one(format!("round({})", c.0))) }
            }
            ("Math", "round") => { let x = need()?; let c = self.x(&x)?; Ok(one(if self.low(&x) { format!("round({})", c.0) } else { format!("floor({} + 0.5)", hug(&c, 5)) })) }
            ("math", "floor") | ("Math", "floor") => {
                let x = need()?;
                if let Some(n) = self.dice(&X::Call(b(X::Dot(b(v("Math")), "floor".into())), a.to_vec())).cloned() { let t = self.plus(&n, -1)?; return Ok(one(format!("random(0, {})", t))) }
                // Math.floor(Math.random() * (max - min + 1))  and then + min
                if let X::Bin(o, p, q) = &x { if o == "/" { return self.x(&X::Bin("//".into(), p.clone(), q.clone())) } }
                let c = self.x(&x)?;
                Ok(one(format!("floor({})", c.0)))
            }
            ("math", "ceil") | ("Math", "ceil") => { let c = self.x(&need()?)?; Ok(one(format!("ceiling({})", c.0))) }
            ("math", "trunc") | ("Math", "trunc") => { let c = self.x(&need()?)?; Ok(one(format!("whole_part({})", c.0))) }
            ("math", "sqrt" | "isqrt") | ("Math", "sqrt") => { let c = self.x(&need()?)?; Ok(one(if w == "isqrt" { format!("floor(sqrt({}))", c.0) } else { format!("sqrt({})", c.0) })) }
            ("", "pow") | ("math", "pow") | ("Math", "pow") if a.len() == 2 => { let c = self.plain_args(a)?; Ok(one(format!("power({}, {})", c[0].0, c[1].0))) }
            ("math" | "Math", "sin" | "cos" | "tan") => { let c = self.x(&need()?)?; self.worth("Lakerek counts angles in degrees, so the angle is turned first"); Ok(one(format!("{}({} * 180 / pi)", w, hug(&c, 6)))) }
            ("math", "radians") => { let c = self.x(&need()?)?; Ok((format!("{} * pi / 180", hug(&c, 6)), 6)) }
            ("math", "degrees") => { let c = self.x(&need()?)?; Ok((format!("{} * 180 / pi", hug(&c, 6)), 6)) }
            ("math" | "Math", "exp") => { let c = self.x(&need()?)?; Ok(one(format!("exp({})", c.0))) }
            ("math" | "Math", "log") if a.len() == 1 => { let c = self.x(&need()?)?; Ok(one(format!("ln({})", c.0))) }
            ("math" | "Math", "log10") => { let c = self.x(&need()?)?; Ok(one(format!("log10({})", c.0))) }
            ("math" | "Math", "hypot") if a.len() == 2 => { let c = self.plain_args(a)?; let sq = |c: &C| if easy(&c.0) { format!("{0} * {0}", c.0) } else { format!("power({}, 2)", c.0) }; Ok(one(format!("sqrt({} + {})", sq(&c[0]), sq(&c[1])))) }
            ("math", "gcd") if a.len() == 2 => { let c = self.plain_args(a)?; Ok(one(format!("gcd({}, {})", c[0].0, c[1].0))) }
            ("math", "factorial") => { let c = self.x(&need()?)?; Ok(one(format!("factorial({})", c.0))) }
            ("", "divmod") if a.len() == 2 => { let (x, y) = (&a[0].1, &a[1].1); let p = self.x(&X::Bin("//".into(), b(x.clone()), b(y.clone())))?; let q = self.x(&X::Bin("%".into(), b(x.clone()), b(y.clone())))?; Ok(one(format!("[{}, {}]", p.0, q.0))) }
            ("String", "fromCharCode") if a.len() == 1 => { let c = self.x(&need()?)?; Ok(one(format!("letter({})", c.0))) }
            ("", "chr") => { let c = self.x(&need()?)?; Ok(one(format!("letter({})", c.0))) }
            ("", "ord") => { let c = self.x(&need()?)?; Ok(one(format!("code({})", c.0))) }
            ("", "hex" | "bin") => { let c = self.x(&need()?)?; self.glue(vec![Pc::Say(if w == "hex" { "0x" } else { "0b" }.into()), Pc::Is(c, if w == "hex" { "x" } else { "b" }.into(), true)]) }
            ("", "input" | "prompt") => { let c = match &first { Some(x) => self.x(x)?, None => one("\"\"") }; Ok(one(format!("ask({})", c.0))) }
            ("", "range") => { let c = self.numbers(a)?; Ok(one(c)) }
            ("", "sum") => {
                let x = self.as_each(&need()?);
                let start = match a.get(1) { Some(s) => { let c = self.x(&s.1)?; if c.0 == "0" { String::new() } else { format!("{} + ", hug(&c, 5)) } } None => String::new() };
                let done = |s: String| if start.is_empty() { one(s) } else { (format!("{}{}", start, s), 5) };
                if let X::Each(_, out, _, r) = &x {
                    if r.len() == 1 {
                        // sum(1 for x in xs if ...)   and   sum(x > 3 for x in xs)
                        if whole(out) == Some(1) && !r[0].2.is_empty() { let c = self.count_each(&r[0].0, &r[0].1, &r[0].2)?; return Ok(done(c.0)) }
                        let from = self.over.len();
                        let lt = self.ty(&r[0].1);
                        let e = self.elem(&lt);
                        self.enter(&r[0].0, &e, false);
                        let ot = self.ty(out);
                        self.over.truncate(from);
                        if ot == T::Bool && r[0].2.is_empty() { let c = self.count_each(&r[0].0, &r[0].1, &[(**out).clone()])?; return Ok(done(c.0)) }
                    }
                }
                let c = self.x(&x)?;
                if matches!(t, T::Dict(..)) { return no("adding up the keys of a dictionary") }
                Ok(done(match c.0.strip_prefix("each(").filter(|t| t.contains("item") && !c.0.starts_with("each(numbers") && !c.0[5..].starts_with(|c: char| c.is_ascii_digit())) { Some(t) if matches!(&x, X::Each(_, _, _, r) if matches!(r[0].1, X::Var(_) | X::Dot(..))) => format!("sum({}", t), _ => format!("sum({})", c.0) }))
            }
            ("", "min" | "max") | ("Math", "min" | "max") => {
                let key = named("key");
                let list: Vec<X> = a.iter().filter(|x| x.0.is_none()).map(|x| x.1.clone()).collect();
                if named("default").is_some() { return no(format!("`{}` with a default", w)) }
                let big = w == "max";
                let l = match &list[..] { [X::Spread(x)] if self.js => (**x).clone(), [x] if !self.js => x.clone(), v => {
                    if key.is_some() || v.iter().any(|x| matches!(x, X::Spread(_))) { return no(format!("this way of using `{}`", w)) }
                    let texts = v.iter().any(|x| self.ty(x) == T::Text);
                    let c: Rr<Vec<String>> = v.iter().map(|x| self.x(x).map(|c| c.0)).collect();
                    let c = c?;
                    return Ok(one(if texts { format!("{}(sorted([{}]))", if big { "last" } else { "first" }, c.join(", ")) } else if c.len() == 1 { c[0].clone() } else { let mut o = c.last().unwrap().clone(); for x in c[..c.len() - 1].iter().rev() { o = format!("{}({}, {})", w, x, o) } o }));
                } };
                if let Some(k) = key {
                    // max(counts, key=counts.get)
                    let lt = self.plain_t(&l);
                    let (name, out) = self.small(&k, 1)?;
                    let list = if let T::Dict(kt, _) = &lt { if num(kt) { return no("a dictionary with numbers as keys here") } format!("keys({})", self.x(&l)?.0) } else { self.list_of(&l)?.0 };
                    if matches!(&l, X::Call(f, _) if matches!(&**f, X::Dot(_, m) if m == "items")) { return no("the biggest pair of a dictionary") }
                    let list = self.one_item(list)?;
                    let e = self.elem(&lt);
                    let from = self.over.len();
                    self.over.push(Here { name: name[0].clone(), t: e, code: "item".into(), off: 0, low: false });
                    let kt = self.ty(&out);
                    let c = self.x(&out);
                    self.over.truncate(from);
                    let c = c?;
                    if num(&kt) && (c.0.contains("biggest(") || c.0.contains("smallest(")) { return Ok(one(if big { format!("first(sorted({}, 0 - {}))", list, hug(&c, 6)) } else { format!("first(sorted({}, {}))", list, c.0) })) }
                    return if num(&kt) { Ok(one(format!("{}({}, {})", if big { "biggest" } else { "smallest" }, list, c.0))) } else { no(format!("`{}` by something that isn't a number", w)) };
                }
                let lt = self.ty(&l);
                match self.elem(&lt) {
                    e if num(&e) => { let l = self.as_each(&l); let c = if matches!(self.plain_t(&l), T::Dict(..)) { return no("the biggest key of a dictionary") } else { self.x(&l)? }; Ok(one(format!("{}({})", if big { "biggest" } else { "smallest" }, c.0))) }
                    T::Text => { let c = self.list_of(&l)?; Ok(one(format!("{}(sorted({}))", if big { "last" } else { "first" }, c.0))) }
                    _ => no(format!("I can't tell what `{}` compares", w)),
                }
            }
            ("", "sorted") => { let down = match named("reverse") { None => false, Some(X::Yes(y)) => y, _ => return no("a sort whose direction is worked out") }; let l = self.as_each(&need()?); self.in_order(&l, named("key").as_ref(), down) }
            ("", "reversed") => { let c = self.list_of(&need()?)?; Ok(one(format!("flipped({})", c.0))) }
            ("", "list" | "tuple") => match first {
                None => Ok(one("[]")),
                Some(x) => {
                    let x = self.as_each(&x);
                    if let X::Var(f) = &x { if self.files.contains_key(f) { let c = self.list_code(&x)?; return Ok(one(c)) } }
                    let c = self.list_of(&x)?;
                    Ok(if easy(&c.0) { one(format!("copy({})", c.0)) } else { c })
                }
            },
            ("", "set" | "Set" | "frozenset") => match first { None => Ok(one("[]")), Some(x) => { let x = self.as_each(&x); let c = self.list_of(&x)?; self.worth("a set has no order in Python. In Lakerek the list keeps the order things were put in"); if self.js { self.made.notes.pop(); } Ok(one(format!("unique({})", c.0))) } },
            ("", "dict" | "Map") => match first {
                None if a.is_empty() => Ok(one("{}")),
                Some(x) if matches!(t, T::Dict(..)) => { let c = self.x(&x)?; Ok(one(format!("copy({})", c.0))) }
                // new Map([["a", 1], ["b", 2]])
                Some(X::List(l)) => { let d: Rr<Vec<(X, X)>> = l.iter().map(|x| match x { X::List(p) | X::Tuple(p) if p.len() == 2 => Ok((p[0].clone(), p[1].clone())), _ => no("this way of making a dictionary") }).collect(); let d = d?; let t = self.ty(&X::Call(b(v(w)), a.to_vec())); let t = if let T::Dict(..) = t { t } else { let kt = self.ty(&d[0].0); let vt = self.ty(&d[0].1); T::Dict(b2(kt), b2(vt)) }; self.want(&X::Dict(d), &t) }
                _ => no("this way of making a dictionary"),
            },
            ("collections", "defaultdict") => Ok(one("{}")),
            ("collections", "Counter") => { if a.is_empty() { return Ok(one("{}")) } no("`Counter` on one line") }
            ("collections", "deque") => match first { None => Ok(one("[]")), Some(x) => { let c = self.list_of(&x)?; Ok(if easy(&c.0) { one(format!("copy({})", c.0)) } else { c }) } },
            ("", "any" | "all") => {
                let word = if w == "any" { "some" } else { "every" };
                let x = self.as_each(&need()?);
                if let X::Each(k, out, _, r) = &x {
                    if r.len() != 1 { return no("two loops in one line") }
                    let X::Each(_, out, _, r) = self.apart(X::Each(*k, out.clone(), None, r.clone())) else { unreachable!() };
                    let from = self.over.len();
                    let mut all: Vec<&X> = vec![&out];
                    all.extend(r[0].2.iter());
                    let c = self.rounds(&r[0].0, &r[0].1, &all, true);
                    let y = self.cond(&out);
                    let f: Rr<Vec<String>> = r[0].2.iter().map(|x| self.cond(x).map(|c| hug(&c, 3))).collect();
                    self.over.truncate(from);
                    let (mut c, y, f) = (c?, y?, f?);
                    if !f.is_empty() { c = format!("only({}, {})", c, f.join(" and ")) }
                    return Ok(one(format!("{}({}, {})", word, c, y.0)));
                }
                if self.elem(&t) != T::Bool { return no(format!("`{}` on a list that isn't yes and no", w)) }
                let c = self.x(&x)?;
                Ok(one(format!("{}({}, item)", word, c.0)))
            }
            ("", "map" | "filter") => { let e = X::Call(b(v(w)), a.to_vec()); let x = self.as_each(&e); if matches!(x, X::Each(..)) { self.x(&x) } else { no(format!("this way of using `{}`", w)) } }
            ("", "zip") => { let n: Vec<X> = (0..a.len()).map(|k| v(&format!("\u{3}z{}", k))).collect(); self.x(&X::Each('l', b(X::Tuple(n.clone())), None, vec![(X::Tuple(n), X::Call(b(v("zip")), a.to_vec()), vec![])])) .map(|c| c) }
            ("", "enumerate") => { let n = vec![v("\u{3}i"), v("\u{3}x")]; self.x(&X::Each('l', b(X::List(n.clone())), None, vec![(X::Tuple(n), X::Call(b(v("enumerate")), a.to_vec()), vec![])])) }
            ("", "format") => { let l = match a.get(1) { Some((_, X::Str(s))) => s.clone(), _ => return no("this way of showing a value") }; let p = self.looked(&need()?, &l)?; let p = [vec![Pc::Say(String::new())], p].concat(); self.glue(p) }
            ("", "isinstance") => no("a check of what kind a value is: in Lakerek a name keeps one kind"),
            ("", "fetch") => { if a.len() > 1 { return no("`fetch` with more than an address") } let c = self.x(&need()?)?; Ok(one(format!("fetch({})", c.0))) }
            ("", "Array") => { let k = self.x(&need()?)?; if a.len() != 1 { return no("this way of making a list") } self.worth("this list starts with zeros"); Ok(one(format!("fill({}, 0)", k.0))) }
            ("random", "randint") if a.len() == 2 => { let c = self.plain_args(a)?; Ok(one(format!("random({}, {})", c[0].0, c[1].0))) }
            ("random", "randrange") => { let (x, z) = if a.len() == 1 { ("0".to_string(), self.plus(&a[0].1, -1)?) } else if a.len() == 2 { (self.x(&a[0].1)?.0, self.plus(&a[1].1, -1)?) } else { return no("`randrange` with steps") }; Ok(one(format!("random({}, {})", x, z))) }
            ("random" | "Math", "random") => { self.worth("this has six numbers after the point"); Ok(("random(0, 999999) / 1000000".into(), 6)) }
            ("random", "choice") => { let c = self.list_of(&need()?)?; Ok(one(format!("pick({})", c.0))) }
            ("copy", "copy" | "deepcopy") => { let c = self.x(&need()?)?; if matches!(self.plain_t(&need()?), T::List(t) if !(num(&t) || *t == T::Text || *t == T::Bool)) && w == "deepcopy" { return no("a copy of a list and everything in it") } Ok(one(format!("copy({})", c.0))) }
            ("json", "dumps") | ("JSON", "stringify") => {
                let x = need()?;
                if a.len() > 1 && (self.js || a.iter().any(|x| x.0.as_deref() == Some("indent"))) { self.worth("this JSON is on one line, without the extra spaces") } else if !self.js { self.worth("Python puts a space after , and : in JSON, and Lakerek doesn't") }
                let c = self.x(&x)?;
                Ok(one(format!("json({})", c.0)))
            }
            ("json", "loads" | "load") | ("JSON", "parse") => no("reading JSON when I can't tell what's in it. Make a thing for it, and use:  read_things(that_thing, words)"),
            ("Object", "keys") => { let c = self.x(&need()?)?; if matches!(t, T::Rec(_) | T::Obj(_)) { return no("the names of the parts of a thing") } Ok(one(format!("keys({})", c.0))) }
            ("Object", "values") => { let c = self.x(&need()?)?; if matches!(t, T::Rec(_) | T::Obj(_)) { return no("all parts of a thing as a list") } Ok(one(format!("values({})", c.0))) }
            ("Object", "entries") => { let c = self.x(&need()?)?; if !matches!(t, T::Dict(..)) || !easy(&c.0) { return no("the names and parts of a thing as a list") } Ok(one(format!("each(keys({0}), [item, {0}[item]])", c.0))) }
            ("Array", "isArray") => no("a check of what kind a value is: in Lakerek a name keeps one kind"),
            ("Array", "from") => { let e = X::Call(b(X::Dot(b(v("Array")), "from".into())), a.to_vec()); let x = self.as_each(&e); if matches!(x, X::Each(..)) { return self.x(&x) } if a.len() > 1 { return no("this way of making a list") } let c = self.list_of(&need()?)?; Ok(if easy(&c.0) { one(format!("copy({})", c.0)) } else { c }) }
            ("os.path", "exists" | "isfile") | ("fs", "existsSync") => { let c = self.x(&need()?)?; Ok(one(format!("exists({})", c.0))) }
            ("os.path", "join") if a.len() > 1 => { let mut p = Vec::new(); for (i, x) in a.iter().enumerate() { if i > 0 { p.push(Pc::Say("/".into())) } p.extend(self.pieces(&x.1, false)?) } self.glue(p) }
            ("fs", "readFileSync" | "readFile") => { let c = self.x(&need()?)?; self.worth("Lakerek leaves out the new line at the end of a file"); Ok(one(format!("load({})", c.0))) }
            ("os", "listdir") | ("fs", "readdirSync") => { let c = match &first { Some(x) => self.x(x)?, None => one("\".\"") }; Ok(one(format!("files({})", c.0))) }
            ("os", "getenv") | ("os.environ", "get") => { let c = self.x(&need()?)?; match a.get(1) { Some(d) => { let d = self.x(&d.1)?; Ok(one(format!("(env({}) or {})", c.0, d.0))) } None => Ok(one(format!("env({})", c.0))) } }
            ("time", "time" | "perf_counter" | "monotonic") | ("Date", "now") => no("the time: Lakerek has  clock()  and  now()  but they count in another way"),
            ("functools", "reduce") if a.len() == 3 => { let e = X::Call(b(X::Dot(b(a[1].1.clone()), "reduce".into())), vec![a[0].clone(), a[2].clone()]); let X::Call(f, x) = e else { unreachable!() }; let X::Dot(l, _) = *f else { unreachable!() }; self.reduce(&l, &x) }
            ("", "typeof") => no("a check of what kind a value is: in Lakerek a name keeps one kind"),
            ("", w) => no(format!("Lakerek has no `{}`", w)),
            (m, w) => no(format!("Lakerek has no `{}.{}`", m, w)),
        }
    }
    fn count_each(&mut self, t: &X, l: &X, conds: &[X]) -> Rr<C> {
        let X::Each(_, _, _, r) = self.apart(X::Each('l', b(X::Num("1".into(), false)), None, vec![(t.clone(), l.clone(), conds.to_vec())])) else { unreachable!() };
        let from = self.over.len();
        let all: Vec<&X> = r[0].2.iter().collect();
        let c = self.rounds(&r[0].0, &r[0].1, &all, true);
        let y: Rr<Vec<String>> = r[0].2.iter().map(|x| { let c = self.cond(x)?; Ok(if conds.len() > 1 { hug(&c, 3) } else { c.0 }) }).collect();
        self.over.truncate(from);
        Ok(one(format!("count({}, {})", c?, y?.join(" and "))))
    }
    fn reduce(&mut self, l: &X, a: Args) -> Rr<C> {
        let (p, out) = self.small(&a[0].1, 2)?;
        let [acc, x, ..] = &p[..] else { return no("this way of using `reduce`") };
        let start = a.get(1).map(|x| x.1.clone());
        if let X::Bin(o, l2, r) = &out {
            let part = if is_var(l2, acc) && !uses(r, acc) { Some((**r).clone()) } else if is_var(r, acc) && !uses(l2, acc) && num(&start.as_ref().map_or(T::Real, |s| self.ty(s))) { Some((**l2).clone()) } else { None };
            if let (Some(e), "+", true) = (part, o.as_str(), start.as_ref().map_or(true, |s| num(&self.ty(s)))) {
                if p.len() > 2 && uses(&e, &p[2]) { return no("this way of using `reduce`") }
                let f = if is_var(&e, x) { l.clone() } else { X::Each('l', b(e), None, vec![(v(x), l.clone(), vec![])]) };
                let s: Vec<(Option<String>, X)> = vec![(None, f)].into_iter().chain(start.map(|s| (None, s))).collect();
                return self.known_fun("", "sum", &s);
            }
        }
        no("this way of using `reduce`")
    }
    // .upper()  .append()  .get() ... on a value whose kind is known
    fn method_of(&mut self, o: &X, t: &T, m: &str, a: Args) -> Rr<C> {
        let arg = |k: usize| a.get(k).map(|x| x.1.clone()).ok_or_else(|| format!("`{}` with nothing in it", m));
        if m == "fill" { if let X::Call(f, n) | X::New(f, n) = o { if let (true, [(_, n)], [(_, x)]) = (is_var(f, "Array"), &n[..], a) { if !matches!(self.ty(x), T::Text | T::Real | T::Bool) { return no("in JavaScript this puts the same list in every place, which is usually a mistake") } let (n, x) = (self.x(n)?, self.x(x)?); return Ok(one(format!("fill({}, {})", n.0, x.0))) } } }
        let l = match m { "join" if !self.js => one(""), "map" | "filter" | "reduce" | "some" | "every" | "find" | "findIndex" | "sort" | "reverse" | "toSorted" | "toReversed" | "items" | "entries" | "forEach" if *t != T::Text => one(""), _ => self.x(o)? };
        let h = hug(&l, 9);
        match (t, m) {
            // --- texts ---
            (_, "join") if !self.js => {
                let sep = self.x(o)?;
                let x = arg(0)?;
                let x = self.as_each(&x);
                let lt = self.ty(&x);
                if !matches!(self.elem(&lt), T::Text | T::Unk) { return no("`join` on a list that isn't all text") }
                let c = self.list_of(&x)?;
                Ok(one(format!("join({}, {})", c.0, sep.0)))
            }
            (T::List(e), "join") => { let sep = match a.first() { Some(x) => self.x(&x.1)?.0, None => "\",\"".into() }; if !num(e) && **e != T::Text && **e != T::Unk && !matches!(&**e, T::Maybe(t) if **t == T::Text) { return no("`join` on a list of things") } Ok(one(format!("join({}, {})", l.0, sep))) }
            (T::Text | T::Unk, "upper" | "toUpperCase") => Ok(one(format!("upper({})", l.0))),
            (T::Text | T::Unk, "lower" | "toLowerCase") => Ok(one(format!("lower({})", l.0))),
            (T::Text | T::Unk, "strip" | "trim") if a.is_empty() => Ok(one(format!("trim({})", l.0))),
            // each line of a file has no new-line sign in Lakerek
            (T::Text, "rstrip") if matches!(a.first(), Some((_, X::Str(s))) if s == "\n") => Ok(l),
            (T::Text, "title") => Ok(one(format!("titlecase({})", l.0))),
            (T::Text, "capitalize") => Ok(one(format!("capital(lower({}))", l.0))),
            (T::Text | T::Unk, "split") => match a.first() {
                None => if self.js { Ok(one(format!("[{}]", l.0))) } else { Ok(one(format!("words({})", l.0))) },
                Some(_) if a.len() > 1 => no("`split` that stops after a few"),
                Some((_, X::Rx(p, _))) if p == "\\s+" => { self.worth("JavaScript adds an empty text when the words start or end with a space"); Ok(one(format!("words({})", l.0))) }
                Some((_, x)) => { if *x == X::Str("\n".into()) || *x == X::Str("\r\n".into()) { return Ok(one(format!("split({}, newline)", l.0))) } let c = self.x(x)?; Ok(one(format!("split({}, {})", l.0, c.0))) }
            },
            (T::Text, "splitlines") => Ok(one(format!("split({}, newline)", l.0))),
            (T::Text | T::Unk, "replace") if !self.js && a.len() == 2 => { let c = self.plain_args(a)?; Ok(one(format!("replace({}, {}, {})", l.0, c[0].0, c[1].0))) }
            (T::Text, "replaceAll") => { let c = self.plain_args(a)?; Ok(one(format!("replace({}, {}, {})", l.0, c[0].0, c[1].0))) }
            (T::Text, "replace") => match (arg(0)?, arg(1)?) {
                (X::Rx(p, f), y) if f.contains('g') && !f.contains('i') && p.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | ',' | '-' | '_' | '"' | '\'')) => { let y = self.x(&y)?; let p = lit(&p)?; Ok(one(format!("replace({}, {}, {})", l.0, p.0, y.0))) }
                // each of these letters
                (X::Rx(p, f), X::Str(y)) if f.contains('g') && !f.contains('i') && plain_letters(&p).is_some() => { let y = lit(&y)?; let mut c = l.0.clone(); for k in plain_letters(&p).unwrap() { c = format!("replace({}, {}, {})", c, lit(&k.to_string())?.0, y.0) } Ok(one(c)) }
                (X::Rx(p, f), X::Str(y)) if f.contains('g') && p == "\\s+" && y == " " => Ok(one(format!("join(words({}), \" \")", l.0))),
                (X::Rx(p, f), X::Str(y)) if f.contains('g') && matches!(p.as_str(), "\\s" | "\\s+") && y.is_empty() => Ok(one(format!("join(words({}), \"\")", l.0))),
                (X::Rx(..), _) => no("a pattern (regular expression)"),
                _ => no("JavaScript's `replace` only changes the first one it finds"),
            },
            (T::Text | T::Unk, "startswith" | "startsWith" | "endswith" | "endsWith") if a.len() == 1 => {
                let w = if m.starts_with('s') { "starts" } else { "ends" };
                if let X::Tuple(v) = arg(0)? { let c: Rr<Vec<String>> = v.iter().map(|x| Ok(format!("{}({}, {})", w, l.0, self.x(x)?.0))).collect(); return Ok((c?.join(" or "), 1)) }
                let c = self.x(&arg(0)?)?;
                Ok(one(format!("{}({}, {})", w, l.0, c.0)))
            }
            (T::Text, "find" | "indexOf" | "index") if a.len() == 1 => { let c = self.x(&arg(0)?)?; if m == "index" { self.worth("Python stops with a problem when it isn't there") } Ok(one(format!("find({}, {})", l.0, c.0))) }
            (T::List(_), "index" | "indexOf") if a.len() == 1 => { let c = self.x(&arg(0)?)?; if m == "index" { self.worth("Python stops with a problem when it isn't there") } Ok(one(format!("find({}, {})", l.0, c.0))) }
            (T::Text, "count") if a.len() == 1 => { let c = self.x(&arg(0)?)?; Ok((format!("length(split({}, {})) - 1", l.0, c.0), 5)) }
            (T::List(_), "count") => { let c = self.x(&arg(0)?)?; if c.0.contains("item") { return no("a list made inside another one") } Ok(one(format!("count({}, item = {})", l.0, hug(&c, 5)))) }
            (T::Text, "isdigit" | "isnumeric" | "isdecimal") if matches!(o, X::Var(n) if self.chars.contains(n)) => Ok((format!("{} in \"0123456789\"", hug(&l, 5)), 4)),
            (T::Text, "isalpha") if matches!(o, X::Var(n) if self.chars.contains(n)) => Ok((format!("lower({0}) != upper({0})", l.0), 4)),
            (T::Text, "isdigit" | "isnumeric" | "isdecimal") => { let c = format!("every(letters_of({}), item in \"0123456789\")", l.0); Ok((format!("{} != \"\" and {}", hug(&l, 5), c), 2)) }
            (T::Text, "isalpha") => Ok((format!("{} != \"\" and every(letters_of({}), lower(item) != upper(item))", hug(&l, 5), l.0), 2)),
            (T::Text, "isalnum") => Ok((format!("{} != \"\" and every(letters_of({}), lower(item) != upper(item) or item in \"0123456789\")", hug(&l, 5), l.0), 2)),
            (T::Text, "isspace") => Ok((format!("{} != \"\" and trim({}) = \"\"", hug(&l, 5), l.0), 2)),
            (T::Text, "isupper") => Ok((format!("{0} = upper({1}) and {0} != lower({1})", hug(&l, 5), l.0), 2)),
            (T::Text, "islower") => Ok((format!("{0} = lower({1}) and {0} != upper({1})", hug(&l, 5), l.0), 2)),
            (T::Text, "ljust" | "rjust" | "center" | "padStart" | "padEnd") if a.get(1).map_or(true, |x| x.1 == X::Str(" ".into())) && matches!(a.first().and_then(|x| whole(&x.1)), Some(1..=999)) => { let p = self.pieces(&X::Call(b(X::Dot(b(o.clone()), m.to_string())), a.to_vec()), false)?; self.glue(p) }
            (T::Text, "zfill" | "ljust" | "rjust" | "center" | "padStart" | "padEnd") => {
                let n = self.x(&arg(0)?)?;
                let with = match a.get(1) { Some(x) => self.x(&x.1)?.0, None => if m == "zfill" { "\"0\"".into() } else { "\" \"".into() } };
                match m { "center" if a.len() == 1 => Ok(one(format!("middle({}, {})", l.0, n.0))), "center" => no("words in the middle with other letters around them"), "ljust" | "padEnd" => Ok(one(format!("right_pad({}, {}, {})", l.0, n.0, with))), _ => Ok(one(format!("left_pad({}, {}, {})", l.0, n.0, with))) }
            }
            (T::Text, "repeat") => { let n = self.x(&arg(0)?)?; Ok((format!("{} * {}", hug(&l, 6), hug(&n, 7)), 6)) }
            (T::Text, "charAt") => { let i = self.plus(&arg(0)?, 0)?; Ok(one(format!("{}[{}]", h, i))) }
            (T::Text, "charCodeAt" | "codePointAt") => { let i = match a.first() { Some(x) => self.plus(&x.1, 0)?, None => "0".into() }; Ok(one(format!("code({}[{}])", h, i))) }
            (T::Text, "concat") => { let e = X::Bin("+".into(), b(o.clone()), b(arg(0)?)); self.x(&e) }
            (T::Text | T::List(_), "slice") | (T::Text, "substring") => { let (f, t) = (a.first().map(|x| x.1.clone()), a.get(1).map(|x| x.1.clone())); let f = if f.as_ref().and_then(whole) == Some(0) { None } else { f }; if m == "substring" && f.as_ref().and_then(whole).map_or(false, |k| k < 0) { return no("`substring` with a number under 0") } self.cut(o, f.as_ref(), t.as_ref(), None) }
            (T::Text | T::List(_) | T::Set(_) | T::Unk, "includes" | "has") => self.compare_in(&arg(0)?, o),
            (T::Dict(..), "has") => self.compare(&[arg(0)?, o.clone()], &["in".to_string()]),
            (T::List(_) | T::Text, "at") => { let i = self.index(o, &arg(0)?)?; Ok(one(format!("{}[{}]", h, i))) }
            (T::Text, "format") => { let X::Str(s) = o else { return no("this way of showing values") }; let s = s.clone(); let p = self.format(&s, a)?; self.glue(p) }
            (t, "toFixed" | "toString") if num(t) || *t == T::Bool || *t == T::Unk => { if a.len() == 1 && m == "toString" { return no("a number in another counting system") } let p = self.pieces(&X::Call(b(X::Dot(b(o.clone()), m.to_string())), a.to_vec()), false)?; let p = if p.len() == 1 && matches!(&p[0], Pc::Is(_, l, _) if !l.is_empty()) { p } else { p }; self.glue(p) }
            (T::Text, "toString") => Ok(l),
            // --- lists ---
            (_, "map" | "filter") if self.js => { let e = X::Call(b(X::Dot(b(o.clone()), m.to_string())), a.to_vec()); let x = self.as_each(&e); if matches!(x, X::Each(..)) { self.x(&x) } else { let _ = self.small(&arg(0)?, 1)?; no(format!("this way of using `{}`", m)) } }
            (T::List(_), "some" | "every") => { let (c, y) = self.over_list(o, &arg(0)?, true)?; Ok(one(format!("{}({}, {})", m, c, y.0))) }
            (T::List(e), "find") => { let (c, y) = self.over_list(o, &arg(0)?, true)?; match &**e { T::Obj(_) => Ok(one(format!("first_where({}, {}, nothing)", c, y.0))), T::Text => { self.worth("when nothing is found, this gives an empty text"); Ok(one(format!("first_where({}, {}, \"\")", c, y.0))) } _ => no("`find` that may find nothing, in a list whose things have no class of their own") } }
            (T::List(_), "findIndex") => { let (c, y) = self.over_list(o, &arg(0)?, true)?; Ok(one(format!("place_where({}, {})", c, y.0))) }
            (T::List(_), "reduce") => self.reduce(o, a),
            (T::List(_), "copy") => Ok(one(format!("copy({})", l.0))),
            (T::Dict(..), "copy") => Ok(one(format!("copy({})", l.0))),
            (T::List(_), "concat") => { let c = self.x(&arg(0)?)?; if !matches!(self.ty(&arg(0)?), T::List(_)) { return no("`concat` with something that isn't a list") } Ok((format!("{} + {}", hug(&l, 5), hug(&c, 6)), 5)) }
            (T::List(_), "pop") if a.is_empty() => Ok(one(format!("pop({})", l.0))),
            (T::List(_), "pop") => { let i = self.index(o, &arg(0)?)?; Ok(one(format!("take({}, {})", l.0, i))) }
            (T::List(_), "shift" | "popleft") => Ok(one(format!("take({}, 0)", l.0))),
            (T::List(_), "toReversed") => { let c = self.x(o)?; Ok(one(format!("flipped({})", c.0))) }
            (T::List(_), "reverse") => match self.fresh(o) { Some(x) => { let c = self.list_of(&x)?; Ok(one(format!("flipped({})", c.0))) } None => no("a list that's turned around in the middle of a line") },
            (T::List(_), "sort" | "toSorted") if self.js => {
                let x = match if m == "toSorted" { Some(o.clone()) } else { self.fresh(o) } { Some(x) => x, None => return no("a list that's sorted in the middle of a line") };
                self.js_sort(&x, a)
            }
            (T::List(e), "flat") => { let _ = e; no("`flat`") }
            (T::Set(_), "union") | (T::Set(_), "intersection") | (T::Set(_), "difference") => { let s = match m { "union" => "|", "intersection" => "&", _ => "-" }; let x = X::Bin(s.into(), b(o.clone()), b(arg(0)?)); self.x(&x) }
            (T::Set(_), "issubset") => { let c = self.x(&arg(0)?)?; Ok(one(format!("every({}, item in {})", l.0, hug(&c, 5)))) }
            (T::Set(_), "values") => Ok(one(format!("copy({})", l.0))),
            // --- dictionaries ---
            (T::Dict(k, _), "keys") => Ok(one(if num(k) { format!("each(keys({}), number(item))", l.0) } else { format!("keys({})", l.0) })),
            (T::Dict(..), "values") => Ok(one(format!("values({})", l.0))),
            (T::Dict(k, _), "items" | "entries") => { let c = self.x(o)?; if !easy(&c.0) || num(k) { return no("the pairs of a dictionary as a list") } Ok(one(format!("each(keys({0}), [item, {0}[item]])", c.0))) }
            (T::Dict(_, vt), "get") => {
                let k = self.key(&arg(0)?)?;
                match a.get(1) {
                    Some((_, d)) if *d != X::None => { let d = self.want(d, vt)?; Ok(one(format!("({}[{}] or {})", h, k.0, hug(&d, 5)))) }
                    _ => match &**vt {
                        T::Obj(_) => Ok((format!("if {} has {} then {}[{}] else nothing", l.0, hug(&k, 5), l.0, k.0), 0)),
                        T::Text => { self.worth("where the other program gets an empty value, this gets an empty text"); Ok(one(format!("({}[{}] or \"\")", h, k.0))) }
                        // in JavaScript people check with has first
                        _ if self.js => { self.worth("this stops with a problem when the key isn't there"); Ok(one(format!("{}[{}]", h, k.0))) }
                        _ => no("`get` that may give nothing"),
                    },
                }
            }
            (T::Dict(..), "most_common") => {
                let n = match a.first() { Some(x) => Some(self.x(&x.1)?), None => None };
                if !easy(&l.0) { return no("`most_common` on something made on the same line") }
                let k = format!("sorted(keys({0}), 0 - {0}[item])", l.0);
                Ok(one(format!("each({}, [item, {}[item]])", match n { Some(n) => format!("{}[1 to {}]", k, n.0), None => k }, l.0)))
            }
            (T::Rec(v), "get") => match (arg(0)?, a.len()) { (X::Str(k), _) if v.iter().any(|x| x.0 == k) => Ok(one(format!("{}.{}", h, self.part_name(&k)))), _ => no("a part that may not be there") },
            (T::Reply, "text") => Ok(l),
            (T::Unk, _) => no(format!("I can't tell what kind of value has `{}`", m)),
            _ => no(format!("I don't know how to do `{}` here", m)),
        }
    }
    fn compare_in(&mut self, k: &X, l: &X) -> Rr<C> {
        let (c, k) = (self.x(l)?, self.x(k)?);
        Ok((format!("{} in {}", hug(&k, 5), hug(&c, 5)), 4))
    }
    fn js_sort(&mut self, l: &X, a: Args) -> Rr<C> {
        match a.first() {
            Some((_, f)) => self.sort_by(l, f),
            None => { let t = self.ty(l); if self.elem(&t) == T::Text { let c = self.list_of(l)?; Ok(one(format!("sorted({})", c.0))) } else { no("JavaScript sorts numbers like texts here (10 before 9), which is usually a mistake") } }
        }
    }

    // ---- a whole line that's one call ----
    pub fn act(&mut self, e: &X) -> Rr<()> {
        let line = self.line;
        let st = |d: D| S { line, last: line, d };
        match e {
            X::Str(_) | X::None | X::Num(..) => return Ok(()),
            // by_year.setdefault(year, []).append(name)
            X::Call(f, a) if matches!(&**f, X::Dot(d, _) if matches!(&**d, X::Call(g, _) if matches!(&**g, X::Dot(_, m) if m == "setdefault"))) => {
                let X::Dot(d, m) = &**f else { unreachable!() };
                let X::Call(g, k) = &**d else { unreachable!() };
                let X::Dot(home, _) = &**g else { unreachable!() };
                let next = X::Call(b(X::Dot(b(X::At(home.clone(), b(k[0].1.clone()))), m.clone())), a.clone());
                return self.lines_of(&[st(D::Do((**d).clone())), st(D::Do(next))]);
            }
            X::And(v) if v.len() == 2 => { let c = st(D::If(vec![(v[0].clone(), vec![st(D::Do(v[1].clone()))])], None)); return self.lines_of(&[c]) }
            X::If(c, x, y) => { let c = st(D::If(vec![((**c).clone(), vec![st(D::Do((**x).clone()))])], Some(vec![st(D::Do((**y).clone()))]))); return self.lines_of(&[c]) }
            X::Each(..) => return no("a list that isn't kept"),
            _ => {}
        }
        let (X::Call(f, a) | X::New(f, a)) = e else { return no("this line does nothing by itself") };
        // (async () => { ... })()
        if let X::Fun(p, body) = &**f { if let (true, Body::Many(b)) = (p.is_empty() && a.is_empty(), &**body) { if any_give(b) { return no("a function that's called right where it's made") } return self.lines_of(b) } }
        // words that a route needs
        match word(f) {
            "\u{4}refuse" => { let c = self.say(&a[1].1)?; let n = self.x(&a[0].1)?; self.put(format!("refuse {} {}", n.0, c.0)); return Ok(()) }
            "\u{4}serve" => { let c = self.x(&a[0].1)?; self.put(format!("serve {}", c.0)); return Ok(()) }
            "\u{4}share" => { let c: Rr<Vec<String>> = a.iter().map(|x| self.x(&x.1).map(|c| c.0)).collect(); self.put(format!("share {}", c?.join(", "))); return Ok(()) }
            _ => {}
        }
        if let X::Var(n) = &**f {
            if let Some((m, w)) = self.known(n) {
                match (m.as_str(), w.as_str()) {
                    ("", "print") if !self.js => return self.print(a),
                    ("", "exit" | "quit") | ("sys", "exit") => { if let Some(x) = a.first() { if self.ty(&x.1) == T::Text { let c = self.x(&x.1)?; self.put(format!("print({})", c.0)) } } self.put("quit()"); return Ok(()) }
                    ("", "delete") => { let [(_, x)] = &a[..] else { return no("`delete` here") }; let x = match x { X::Dot(a, f) if matches!(self.plain_t(a), T::Dict(..)) => X::At(a.clone(), b(X::Str(f.clone()))), x => x.clone() }; return self.lines_of(&[st(D::Del(vec![x]))]) }
                    ("", "alert") => { let c = self.say(&a[0].1)?; self.put(format!("print({})", c.0)); return Ok(()) }
                    ("time", "sleep") => { let c = self.x(&a[0].1)?; self.put(format!("wait({})", c.0)); return Ok(()) }
                    ("random", "shuffle") => { let c = self.x(&a[0].1)?; self.put(format!("shuffle({})", c.0)); return Ok(()) }
                    _ => {}
                }
            }
            let c = self.call(f, a)?;
            self.put(c.0);
            return Ok(());
        }
        let X::Dot(o, m) = &**f else { return no("calling something that isn't a name") };
        if let Some(md) = self.module(o).map(|m| m.to_string()) {
            let first = a.first().map(|x| x.1.clone());
            match (md.as_str(), m.as_str()) {
                ("console", "log" | "info" | "error" | "warn") => { if m != "log" && m != "info" { self.worth("this went to the place for errors, now it's shown like the rest") } return self.print(a) }
                ("process.stdout", "write") | ("sys.stdout", "write") => {
                    let x = first.ok_or("nothing to write")?;
                    let x = match &x { X::Str(s) if s.ends_with('\n') => Some(X::Str(s[..s.len() - 1].to_string())), X::Fmt(b) => match b.last() { Some(Bit::Say(s)) if s.ends_with('\n') => { let mut b = b.clone(); let s = s[..s.len() - 1].to_string(); b.pop(); b.push(Bit::Say(s)); Some(X::Fmt(b)) } _ => None }, _ => None }.map_or((x.clone(), false), |y| (y, true));
                    let c = self.say(&x.0)?;
                    let l = if x.1 { if self.put { format!("put_line({})", c.0) } else { format!("print({})", c.0) } } else { format!("put_words({})", c.0) };
                    self.put(l);
                    return Ok(());
                }
                ("sys", "exit") | ("process", "exit") => { if let Some(x) = &first { if self.ty(x) == T::Text { let c = self.x(x)?; self.put(format!("print({})", c.0)) } else if whole(x) != Some(0) { self.worth("Lakerek's quit() has no number that says how it went") } } self.put("quit()"); return Ok(()) }
                ("time", "sleep") => { let c = self.x(&first.ok_or("how long to wait")?)?; self.put(format!("wait({})", c.0)); return Ok(()) }
                ("random", "shuffle") => { let c = self.x(&first.ok_or("what to shuffle")?)?; self.put(format!("shuffle({})", c.0)); return Ok(()) }
                ("random", "seed") => { let c = self.x(&first.ok_or("a seed")?)?; self.worth("the same seed gives other numbers in Lakerek than in Python"); self.put(format!("seed({})", c.0)); return Ok(()) }
                ("fs", "writeFileSync" | "writeFile") if a.len() > 1 => { let (p, t) = (self.x(&a[0].1)?, self.x(&a[1].1)?); self.put(format!("save({}, {})", p.0, t.0)); return Ok(()) }
                ("fs", "appendFileSync" | "appendFile") if a.len() > 1 => {
                    let l = match &a[1].1 { X::Fmt(b) => match b.last() { Some(Bit::Say(s)) if s.ends_with('\n') => { let mut b = b.clone(); let s = s[..s.len() - 1].to_string(); b.pop(); b.push(Bit::Say(s)); Some(X::Fmt(b)) } _ => None }, X::Str(s) if s.ends_with('\n') => Some(X::Str(s[..s.len() - 1].to_string())), X::Bin(o, a, c) if o == "+" && **c == X::Str("\n".into()) => Some((**a).clone()), _ => None };
                    let Some(l) = l else { return no("this adds to a file without a new line at the end, and Lakerek's append always makes one") };
                    let (p, t) = (self.x(&a[0].1)?, self.x(&l)?);
                    self.put(format!("append({}, {})", p.0, t.0));
                    return Ok(());
                }
                ("fs", "unlinkSync") | ("os", "remove" | "unlink") => { let c = self.x(&first.ok_or("which file")?)?; self.put(format!("delete_file({})", c.0)); return Ok(()) }
                ("os", "makedirs" | "mkdir") | ("fs", "mkdirSync") => { let c = self.x(&first.ok_or("which folder")?)?; self.put(format!("make_folder({})", c.0)); return Ok(()) }
                ("json", "dump") => { if let Some(X::Var(f)) = a.get(1).map(|x| x.1.clone()) { if let Some((_, t, _)) = self.files.get(&f).cloned() { if !t.is_empty() { let c = self.known_fun("json", "dumps", a)?; self.put(format!("{} += {}", t, c.0)); return Ok(()) } } } return no("JSON into something that isn't an open file") }
                (md, m) => return no(format!("Lakerek has no `{}.{}`", md, m)),
            }
        }
        if let X::Call(s, _) = &**o {
            if is_var(s, "super") && m == "__init__" {
                let c = self.funs[self.cur].class.and_then(|c| self.classes[c].base);
                let Some(c) = c else { return Ok(()) };
                let mut i = Some(c);
                while let Some(k) = i { if self.classes[k].init.is_some() { break } i = self.classes[k].base }
                let Some(i) = i else { return Ok(()) };
                let k = self.classes[i].init.unwrap();
                if self.classes[i].simple {
                    // the base only remembers its inputs, so say them here
                    let ins = self.classes[i].inputs.clone();
                    for (f, from) in self.classes[i].make.clone() {
                        let t = self.field(i, &f).unwrap_or(T::Unk);
                        let x = match from { From::In(p) => { let at = ins.iter().position(|x| x.name == p).unwrap(); a.iter().find(|x| x.0.as_ref() == Some(&p)).or_else(|| a.get(at).filter(|x| x.0.is_none())).map(|x| x.1.clone()).or_else(|| ins[at].ready.clone()).ok_or("`super` that doesn't get everything")? } From::Fixed(x) => x };
                        let c = self.want(&x, &t)?;
                        self.put(format!("me.{} = {}", self.part_name(&f), c.0));
                    }
                    return Ok(());
                }
                let a = self.args(k, a)?;
                self.put(format!("me.{}_set_up({})", self.fun_name(&self.classes[i].c.name), a));
                return Ok(());
            }
        }
        // words into an open file
        if let X::Var(n) = &**o {
            if let Some((p, t, _)) = self.files.get(n).cloned() {
                return match m.as_str() {
                    "write" if !t.is_empty() => { let c = self.say(&a[0].1)?; self.put(format!("{} += {}", t, c.0)); Ok(()) }
                    "writelines" if !t.is_empty() => { let c = self.x(&a[0].1)?; self.put(format!("{} += join({}, \"\")", t, c.0)); Ok(()) }
                    "close" => { let _ = p; self.close(n); Ok(()) }
                    _ => no("this way of using a file"),
                };
            }
        }
        if m == "catch" || m == "then" { return no("`.then` and `.catch`") }
        let t = self.plain_t(o);
        if let T::Obj(c) = &t { if self.method(*c, m).is_some() { let c = self.call(f, a)?; self.put(c.0); return Ok(()) } }
        // xs.forEach((x, i) => { ... })
        if m == "forEach" && self.js {
            let g = a.first().map(|x| x.1.clone()).ok_or("`forEach` with nothing in it")?;
            let (p, body) = match &g {
                X::Fun(p, body) => (p.iter().map(|p| p.name.clone()).collect::<Vec<_>>(), match &**body { Body::One(x) => vec![st(D::Do(x.clone()))], Body::Many(b) => b.clone() }),
                g => { let (p, x) = self.small(g, 1)?; (p, vec![st(D::Do(x))]) }
            };
            let mut deep = false;
            fn in_loop(b: &[S], l: bool, y: &mut bool) { for s in b { if matches!(s.d, D::Give(_)) && l { *y = true } let l2 = l || matches!(s.d, D::While(..) | D::DoWhile(..) | D::For(..)); inner(s).into_iter().for_each(|b| in_loop(b, l2, y)) } }
            in_loop(&body, false, &mut deep);
            if deep { return no("`return` in a loop inside `forEach`") }
            let x = v(p.first().map_or("_", |p| p.as_str()));
            let (target, list) = match (p.get(1), &t) {
                (k, T::Dict(..)) => (X::Tuple(vec![v(k.map_or("_", |k| k.as_str())), x]), (**o).clone()),
                (Some(i), _) => (X::Tuple(vec![v(i), x]), X::Call(b(v("enumerate")), vec![(None, (**o).clone())])),
                (None, _) => (x, (**o).clone()),
            };
            let was = self.back.replace((String::new(), String::new(), 0));
            // names made inside are only for the loop
            let list = S { line, last: self.last_line(e), d: D::For(target, list, body) };
            let had = self.made.todo.len();
            let r = self.lines_of2(&list);
            self.back = was;
            let _ = had;
            return r;
        }
        let l = self.x(o)?;
        let h = hug(&l, 9);
        let arg = |k: usize| a.get(k).map(|x| x.1.clone()).ok_or_else(|| format!("`{}` with nothing in it", m));
        let elem = match &t { T::List(t) | T::Set(t) => (**t).clone(), _ => T::Unk };
        // groups[key].append(x)  with defaultdict(list)
        if let (X::At(d, k), "append" | "add") = (&**o, m.as_str()) {
            if let Some(kind @ ('l' | 's')) = self.auto_of(d) {
                let (d, k) = (self.x(d)?, self.key(k)?);
                let c = self.x(&arg(0)?)?;
                self.put(format!("if {} not in {}, {}[{}] = []", hug(&k, 5), d.0, d.0, k.0));
                self.put(if kind == 's' { format!("if {1} not in {0}[{2}], add {1} to {0}[{2}]", d.0, hug(&c, 5), k.0) } else { format!("add {} to {}[{}]", c.0, d.0, k.0) });
                return Ok(());
            }
        }
        match (&t, m.as_str()) {
            (T::List(_) | T::Unk, "append" | "push") => { for x in a { if elem == T::Mix { return no("a list with more than one kind of value") } if let X::Spread(x) = &x.1 { let c = self.x(x)?; let i = self.new_name("one"); self.put(format!("loop {i} in {}, add {i} to {}", c.0, l.0)); continue } let c = self.want(&x.1, &elem)?; self.put(format!("add {} to {}", hug(&c, 1), l.0)) } }
            (T::Set(_), "add") => { let c = self.x(&arg(0)?)?; self.put(format!("if {} not in {}, add {} to {}", hug(&c, 5), hug(&l, 5), c.0, l.0)) }
            (T::Set(_), "discard" | "delete" | "remove") => { let c = self.x(&arg(0)?)?; self.put(format!("remove {} from {}", c.0, l.0)) }
            (T::List(_), "remove") => { let c = self.x(&arg(0)?)?; self.put(format!("remove {} from {}", c.0, l.0)) }
            (T::List(_), "insert") => { let i = self.index(o, &arg(0)?)?; let c = self.want(&arg(1)?, &elem)?; self.put(format!("insert({}, {}, {})", l.0, i, c.0)) }
            (T::List(_), "unshift" | "appendleft") => { let c = self.want(&arg(0)?, &elem)?; self.put(format!("insert({}, 0, {})", l.0, c.0)) }
            (T::List(_), "extend") => { let x = arg(0)?; let c = self.list_code(&x)?; let i = self.new_name("one"); self.put(format!("loop {i} in {c}, add {i} to {}", l.0)) }
            (T::List(_), "splice") => match (a.len(), a.get(1).and_then(|x| whole(&x.1))) { (2, Some(1)) => { let i = self.index(o, &arg(0)?)?; self.put(format!("take({}, {})", l.0, i)) } (3, Some(0)) => { let i = self.index(o, &arg(0)?)?; let c = self.want(&arg(2)?, &elem)?; self.put(format!("insert({}, {}, {})", l.0, i, c.0)) } _ => return no("`splice` that takes out or puts in more than one") },
            (T::List(_), "clear") => { let front = self.name_front(o); self.put(format!("{}{} = []", front, l.0)); if !matches!(**o, X::Dot(..)) { self.worth("this makes a new empty list. If another name holds the same list, that one keeps its things") } }
            (T::Dict(..), "clear") => { let front = self.name_front(o); self.put(format!("{}{} = {{}}", front, l.0)) }
            (T::List(e), "sort") => {
                let c = if self.js { self.js_sort(o, a)? } else { let down = match a.iter().find(|x| x.0.as_deref() == Some("reverse")) { None => false, Some((_, X::Yes(y))) => *y, _ => return no("a sort whose direction is worked out") }; let k = a.iter().find(|x| x.0.as_deref() == Some("key")).map(|x| x.1.clone()); self.in_order(o, k.as_ref(), down)? };
                let _ = e;
                if c.0 == format!("sorted({})", l.0) { self.put(format!("sort({})", l.0)) } else {
                    let front = self.name_front(o);
                    if matches!(&**o, X::Var(n) if self.cur > 0 && self.funs[self.cur].f.inputs.iter().any(|p| p.name == *n)) { return no("a function that sorts the list it's given, by something") }
                    self.put(format!("{}{} = {}", front, l.0, c.0));
                }
            }
            (T::List(_), "reverse") => self.put(format!("reverse({})", l.0)),
            (T::List(_), "pop" | "shift" | "popleft") => { let c = self.call(f, a)?; self.put(c.0) }
            (T::Dict(..), "set") => return self.lines_of(&[st(D::Set(vec![X::At(o.clone(), b(arg(0)?))], arg(1)?))]),
            (T::Dict(..), "delete" | "pop") => { let k = self.key(&arg(0)?)?; self.put(format!("remove {} from {}", k.0, l.0)) }
            (T::Dict(..), "setdefault") => { let (k, d) = (self.key(&arg(0)?)?, self.x(&arg(1)?)?); self.put(format!("if {} not in {}, {}[{}] = {}", hug(&k, 5), l.0, h, k.0, d.0)) }
            (T::Dict(..), "update") => { let x = arg(0)?; if self.auto_of(o) == Some('c') { return no("a Counter that counts more") } if !matches!(self.ty(&x), T::Dict(..)) { return no("`update` with something that isn't a dictionary") } let c = self.x(&x)?; let (k, w) = (self.new_name("name"), self.new_name("its_value")); self.put(format!("loop {}, {} in {}, {}[{}] = {}", k, w, c.0, h, k, w)) }
            _ => { let c = self.call(f, a)?; if !c.0.contains('(') { return no("this line does nothing by itself") } return no(format!("I don't know how to do `{}` here", m)) }
        }
        Ok(())
    }
    fn name_front(&mut self, o: &X) -> &'static str {
        match o { X::Var(n) if self.cur > 0 && !self.funs[self.cur].locals.contains(n) => "shared ", _ => "" }
    }
    fn last_line(&self, e: &X) -> usize {
        let mut l = self.line;
        look_x(e, &mut |x| if let X::Fun(_, b) = x { if let Body::Many(b) = &**b { each_s(b, &mut |s| l = l.max(s.last)) } });
        l
    }
    // lines that came from one line: all of them work, or none
    fn lines_of(&mut self, b: &[S]) -> Rr<()> {
        let n = self.made.todo.len();
        self.block(b);
        if self.made.todo.len() > n && b.len() == 1 { let why = self.made.todo[n].2.clone(); self.made.todo.truncate(n); return Err(why) }
        Ok(())
    }
    // the lines inside may have notes of their own
    fn lines_of2(&mut self, s: &S) -> Rr<()> {
        let D::For(t, l, body) = &s.d else { return Ok(()) };
        let last = s.last;
        let s2 = S { line: s.line, last, d: D::For(t.clone(), l.clone(), body.clone()) };
        self.go(&s2)
    }
    fn print(&mut self, a: Args) -> Rr<()> {
        let named = |n: &str| a.iter().find(|x| x.0.as_deref() == Some(n)).map(|x| x.1.clone());
        let list: Vec<X> = a.iter().filter(|x| x.0.is_none()).map(|x| x.1.clone()).collect();
        let sep = match named("sep") { Some(X::Str(s)) => s, None => " ".into(), _ => return no("a `sep` that's worked out") };
        let end = match named("end") { Some(X::Str(s)) => Some(s).filter(|s| s != "\n"), None => None, _ => return no("an `end` that's worked out") };
        if named("file").is_some() { self.worth("this went to another place than the screen's own text") }
        let mut parts: Vec<Vec<Pc>> = Vec::new();
        for x in &list {
            parts.push(match x {
                X::Spread(x) => {
                    let t = self.ty(x);
                    let e = self.elem(&t);
                    let c = self.list_of(x)?;
                    let p = self.show(&one("item"), &e, false)?;
                    let g = self.glue(p)?;
                    vec![Pc::Is(one(if g.0 == "item" || g.0 == "text(item)" { format!("join({}, {})", c.0, lit(&sep)?.0) } else { format!("join(each({}, {}), {})", c.0, g.0, lit(&sep)?.0) }), String::new(), true)]
                }
                x => self.pieces(x, false)?,
            });
        }
        let glued = |parts: Vec<Vec<Pc>>, sep: &str| { let mut p = Vec::new(); for (i, x) in parts.into_iter().enumerate() { if i > 0 { p.push(Pc::Say(sep.to_string())) } p.extend(x) } p };
        if self.put || end.is_some() {
            let mut p = glued(parts, &sep);
            let word = match end { Some(e) if e.ends_with('\n') => { p.push(Pc::Say(e[..e.len() - 1].to_string())); "put_line" } Some(e) => { p.push(Pc::Say(e)); "put_words" } None => "put_line" };
            let word = if self.put { word } else { "print" };
            let c = self.glue(p)?;
            self.put(format!("{}({})", word, c.0));
            return Ok(());
        }
        if sep != " " { let c = self.glue(glued(parts, &sep))?; self.put(format!("print({})", c.0)); return Ok(()) }
        let c: Rr<Vec<String>> = parts.into_iter().map(|p| match &p[..] { [Pc::Is(c, l, _)] if l.is_empty() => Ok(if c.1 == 0 { format!("({})", c.0) } else { c.0.clone() }), _ => self.glue(p).map(|c| c.0) }).collect();
        let c = c?;
        let c = if c.len() == 1 { c[0].strip_prefix('(').and_then(|t| t.strip_suffix(')')).filter(|t| t.starts_with("if ")).map(|t| t.to_string()).unwrap_or(c[0].clone()) } else { c.join(", ") };
        self.put(format!("print({})", c));
        Ok(())
    }
}
// [.,!?]  or  \.   when there's nothing special in it
fn plain_letters(p: &str) -> Option<Vec<char>> {
    let t = match p.strip_prefix('[').and_then(|t| t.strip_suffix(']')) { Some(t) if !t.starts_with('^') => t, Some(_) => return None, None => if p.starts_with('\\') && p.chars().count() == 2 { p } else { return None } };
    let k: Vec<char> = t.chars().collect();
    let (mut o, mut i) = (Vec::new(), 0);
    while i < k.len() {
        if k[i] == '\\' { i += 1; if k.get(i)?.is_alphanumeric() { return None } }
        else if k[i] == '-' && i > 0 && i + 1 < k.len() { return None }
        o.push(k[i]);
        i += 1;
    }
    Some(o)
}
fn b2(t: T) -> Box<T> {
    Box::new(t)
}
fn any_give(b: &[S]) -> bool {
    let mut y = false;
    each_s(b, &mut |s| y |= matches!(s.d, D::Give(_)));
    y
}
