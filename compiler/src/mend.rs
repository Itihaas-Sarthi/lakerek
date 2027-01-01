// the second half of `lakerek fix`: for a mistake with no sure answer it tries many small changes,
// checks the whole program again after each, and keeps the smallest one that really clears the mistake
use crate::fix::Row;
use crate::*;
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
enum Edit {
    Set(usize, String),
    Put(usize, String), // a new line in front of this one
    Cut(usize),
    Move(usize, usize), // this line goes in front of that one
}
#[derive(Clone, Debug)]
struct Try {
    edits: Vec<Edit>,
    cost: f64,
    both: bool,  // the name's changed where it's made: as good as changing where it's used
    guess: bool, // it works, but only the person knows if it's what they meant
}
// a mistake with two or more answers that are just as good
pub struct Ask {
    pub line: usize,
    pub text: String,
    pub msg: String,
    pub ways: Vec<String>,
}

// ---- a line in pieces ----
#[derive(Clone, Copy, Debug, PartialEq)]
enum K {
    Word,
    Num,
    Text,
    Sign,
}
#[derive(Clone, Copy, Debug)]
struct Bit {
    k: K,
    s: usize,
    e: usize,
}
fn bits(t: &str) -> Vec<Bit> {
    let c: Vec<(usize, char)> = t.char_indices().collect();
    let at = |i: usize| c.get(i).map_or(t.len(), |x| x.0);
    let all: Vec<char> = c.iter().map(|x| x.1).collect();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < c.len() {
        let (s, ch) = c[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        let k = if ch == '"' || ch == '\'' {
            match Some(text_end(&all, i + 1, &[ch])).filter(|z| *z < c.len()) {
                Some(z) => {
                    j = z + 1;
                    K::Text
                }
                None => K::Sign,
            }
        } else if ch.is_ascii_digit() {
            while j < c.len() && (c[j].1.is_ascii_digit() || c[j].1 == '.' && c.get(j + 1).map_or(false, |x| x.1.is_ascii_digit())) {
                j += 1;
            }
            K::Num
        } else if ch.is_alphabetic() || ch == '_' {
            while j < c.len() && (c[j].1.is_alphanumeric() || c[j].1 == '_') {
                j += 1;
            }
            K::Word
        } else {
            if j < c.len() && ["==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "**", "//", "++", "--"].contains(&&t[s..at(j + 1)]) {
                j += 1;
            }
            K::Sign
        };
        out.push(Bit { k, s, e: at(j) });
        i = j;
    }
    out
}

// A line with a quote mark missing: it can't be told yet which words are text. Gives where the first quote mark is
fn unsure(code: &str, b: &[Bit]) -> Option<usize> {
    let quote = |x: &&Bit| code[x.s..].starts_with(['"', '\'']);
    b.iter().filter(quote).any(|x| x.k == K::Sign).then(|| b.iter().find(quote).map_or(0, |x| x.s))
}
// is this word surely code? On a line like that, only its first word and one with a ( after it, in front of the quote marks
fn sure(b: &[Bit], i: usize, from: Option<usize>, code: &str) -> bool {
    from.map_or(true, |q| b[i].s < q && (i == 0 || b.get(i + 1).map_or(false, |x| code[x.s..].starts_with('('))))
}

// ---- the words a program can use ----
struct Words {
    own: HashMap<String, usize>, // every word in the program outside text, and how often
    made: HashSet<String>,       // the ones that get a value, or are functions, things, parts...
    calls: HashSet<String>,      // words that come with Lakerek
    well: HashSet<String>,       // names with a first value that doesn't need the name itself, like  hits = hits + 1  does
}
fn all_words(rows: &[Row]) -> Words {
    let (mut own, mut made, mut lean) = (HashMap::new(), HashSet::new(), HashMap::new());
    let mut maybe = Vec::new(); // words that could be text
    for r in rows {
        let (code, _) = split_comment(&r.text);
        let b = bits(code);
        let w = |i: usize| b.get(i).filter(|x| x.k == K::Word).map(|x| code[x.s..x.e].to_lowercase());
        let mut say = |s: String| *own.entry(s).or_insert(0) += 1;
        let from = unsure(code, &b);
        for (i, x) in b.iter().enumerate() {
            match x.k {
                K::Word if !sure(&b, i, from, code) => maybe.push(code[x.s..x.e].to_lowercase()),
                K::Word => say(code[x.s..x.e].to_lowercase()),
                // "hi {name}"
                K::Text => code[x.s..x.e].split('{').skip(1).filter_map(|p| p.split_once('}')).for_each(|(p, _)| bits(p).iter().filter(|y| y.k == K::Word).for_each(|y| say(p[y.s..y.e].to_lowercase()))),
                _ => {}
            }
        }
        match w(0).as_deref() {
            Some("function" | "thing" | "choices" | "remember") => b.iter().filter(|x| x.k == K::Word).skip(1).for_each(|x| { made.insert(code[x.s..x.e].to_lowercase()); }),
            Some("loop") => { w(1).into_iter().for_each(|n| { made.insert(n); }) }
            Some("saved" | "live" | "fixed") => { w(1).into_iter().for_each(|n| { made.insert(n); }) }
            Some(n) if b.get(1).map_or(false, |x| ["=", "+=", "-="].contains(&&code[x.s..x.e])) => {
                made.insert(n.to_string());
                let itself = &code[b[1].s..b[1].e] != "=" || b[2..].iter().any(|x| x.k == K::Word && code[x.s..x.e].to_lowercase() == n);
                let all = lean.entry(n.to_string()).or_insert(true);
                *all &= itself;
            }
            _ => {}
        }
        // low, high = 1, 10
        if let Some(p) = b.iter().position(|x| &code[x.s..x.e] == "=") {
            if p > 1 && b[..p].iter().enumerate().all(|(i, x)| if i % 2 == 0 { x.k == K::Word } else { &code[x.s..x.e] == "," }) {
                b[..p].iter().step_by(2).for_each(|x| { made.insert(code[x.s..x.e].to_lowercase()); });
            }
        }
    }
    for m in maybe {
        if made.contains(&m) || own.contains_key(&m) {
            *own.entry(m).or_insert(0) += 1;
        }
    }
    let calls = all_builtins().map(|b| b.0.to_string()).chain(lib_names().map(|s| s.to_string())).collect();
    let well = made.iter().filter(|n| !lean.get(*n).copied().unwrap_or(false)).cloned().collect();
    Words { own, made, calls, well }
}
fn key_words() -> impl Iterator<Item = &'static str> {
    const MORE: &[&str] = &["while", "until", "in", "to", "from", "by", "live", "saved", "fixed", "add", "remove", "has", "is", "and", "or", "not", "then", "else", "return", "yes", "no", "true", "false", "item", "count", "pressed", "tapped", "function", "thing", "loop", "if", "end", "check", "otherwise", "test", "expect", "try", "loopend", "skip", "down", "each", "only", "sort", "red", "green", "blue", "yellow", "orange", "purple", "pink", "white", "black", "gray", "cyan", "brown", "sky", "sand", "left", "right", "up", "space", "enter", "escape", "shift", "unless", "when", "page", "needs", "promise", "always", "bold", "big", "small", "center", "hidden", "me", "my", "contains", "starts", "ends", "with", "every", "some", "wait", "start", "all", "seconds", "second", "minutes", "times", "get", "post", "put", "patch", "delete", "swap", "every", "fails", "it", "import", "as", "style", "tag", "send", "say", "must", "at", "set", "remember", "result", "problem", "field", "head", "drawing", "live", "test", "play", "pause", "choices", "nothing", "else", "nothing", "between"];
    KEYWORDS.iter().copied().chain(MORE.iter().copied()).chain(PAGE_BLOCKS.iter().chain(PAGE_WORDS).copied().filter(|_| page_on()))
}
// ordinary words, to tell a typo from the name that was meant
fn plain_word(w: &str) -> bool {
    static L: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    const MORE: &str = "name names age score scores total player players enemy enemies item items thing things done open close closed price prices cart order orders shop goods good cake cakes mug money cost coins coin lives life level levels speed power health hero bird ball ship rock rocks star stars wall walls door doors key keys map tile tiles user users friend friends team teams person people kid kids adult boy girl dog dogs cat cats pet pets animal animals book books page pages title words word letter letters line lines row rows column columns text number numbers list lists guess guesses answer answers question questions secret secrets password word list time timer seconds minutes hours day days week month year years today date dates first last next before after start end stop best worst most high low big small left right top bottom wide tall width height size sizes color colour colours colors red green blue x y z dx dy vx vy angle turn turns distance place places spot spots point points path paths way ways step steps move moves jump jumps hit hits miss shot shots bullet bullets bomb bombs fire water food apple apples fruit fruits paid pay bill bills tax tip sum average count counter amount many much weight message messages note notes task tasks todo job jobs work phone email address city country street house home school class grade grades mark marks student students teacher test tests result results winner loser win lose game games round rounds card cards deck hand dice roll choice choices option options menu picture pictures photo photos sound sounds song songs music video file files data box boxes button buttons link links chart table value values info about ready visible hidden show size greeting hello square double half add area volume greet attack buy sell reset update draw visit visits clicks click total totals empty full banner wanted found";
    let l = L.get_or_init(|| MORE.split(' ').map(String::from).chain(lib_names().flat_map(|n| n.split('_').filter(|w| w.len() > 3).map(String::from).collect::<Vec<_>>())).collect());
    l.contains(w) || w.contains('_') && w.split('_').all(|p| l.contains(p) || p.len() < 2)
}
impl Words {
    fn known(&self, w: &str) -> bool {
        self.made.contains(w) || self.calls.contains(w) || key_words().any(|k| k == w)
    }
    // words that look like this one, each with how unlikely it is
    fn near(&self, w: &str, first: bool, called: bool, dotted: bool) -> Vec<(String, f64)> {
        let n = w.chars().count();
        let plain = |s: &str| s.replace('_', "");
        let once = |s: &str| { let mut o = String::new(); s.chars().for_each(|c| if !o.ends_with(c) { o.push(c) }); o };
        let far = |c: &str| -> Option<f64> {
            if c == w || c.chars().count() < 2 {
                return None;
            }
            if plain(c) == plain(w) {
                return Some(0.4);
            }
            if n < 2 || (c.chars().count() as i64 - n as i64).abs() > 2 {
                return None;
            }
            let d = lev(w, c);
            if n < 3 && !(first && c.len() == 2) {
                return None;
            }
            let most = if n <= 3 { 1 } else if n <= 7 { 2 } else { 3 };
            if d > most || d * 2 > n.max(2) {
                return None;
            }
            let mut k = d as f64;
            if once(c) == once(w) {
                k -= 0.4;
            }
            // iprnt   rihgt:  the same letters in another order
            let mix = |s: &str| { let mut v: Vec<char> = s.chars().collect(); v.sort(); v };
            let mixed = n > 2 && mix(c) == mix(w);
            if mixed {
                k = k.min(1.1);
            }
            if c.chars().next() != w.chars().next() {
                k += if mixed { 0.2 } else { 0.6 };
            }
            if n <= 3 {
                k += 0.5;
            }
            // `name` was hardly meant to be `naame`
            if plain_word(w) && !plain_word(c) {
                k += 0.6;
            }
            Some(k)
        };
        let mut out: HashMap<String, f64> = HashMap::new();
        let mut say = |c: &str, k: f64| { let e = out.entry(c.to_string()).or_insert(99.0); *e = e.min(k); };
        for (c, times) in &self.own {
            // a word that's only here is no help, unless it gets its value here
            if *times < 2 && !self.made.contains(c) {
                continue;
            }
            if let Some(k) = far(c) {
                let made = self.made.contains(c);
                say(c, k - if made { 0.5 } else { 0.1 } - (*times as f64).min(6.0) * 0.03 + if first && !made { 0.2 } else { 0.0 });
            }
        }
        if dotted && lev(w, "input") <= 2 {
            say("input", 0.5);
        }
        if !dotted {
            for c in key_words() {
                if let Some(k) = far(c) {
                    say(c, k - if first { 0.5 } else { 0.25 });
                }
            }
            for c in &self.calls {
                if let Some(k) = far(c) {
                    say(c, k + if called || first { -0.2 } else { 0.6 } + if SOFT.iter().any(|b| b.0 == c.as_str()) || BUILTINS.iter().any(|b| b.0 == c.as_str()) { 0.0 } else { 0.35 });
                }
            }
        }
        let mut v: Vec<(String, f64)> = out.into_iter().collect();
        v.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        v.truncate(6);
        v
    }
}

// ---- small changes to try ----
fn deep(l: &str) -> usize {
    l.len() - l.trim_start().len()
}
fn gap(l: &str) -> &str {
    &l[..deep(l)]
}
fn first_word(l: &str) -> String {
    l.trim_start().split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("").to_lowercase()
}
// what an  end  has to say for the block this line opens
fn opens(l: &str) -> Option<&'static str> {
    let code = split_comment(l).0.trim_end();
    let b = bits(code);
    let comma = {
        let mut d = 0;
        b.iter().any(|x| {
            let s = &code[x.s..x.e];
            if x.k == K::Sign {
                d += matches!(s, "(" | "[" | "{") as i32 - matches!(s, ")" | "]" | "}") as i32;
            }
            s == "," && d == 0
        })
    };
    Some(match first_word(l).as_str() {
        "if" | "unless" if !comma => "if",
        "loop" if !comma => "loop",
        "function" if code.ends_with('=') => "function",
        "check" => "check",
        "try" if b.len() == 1 => "try",
        "test" => "test",
        "when" => "when",
        w if page_on() => PAGE_BLOCKS.iter().copied().find(|p| *p == w && (*p != "button" || !comma) && !["tag", "on"].contains(p))?,
        _ => return None,
    })
}

fn tries(rows: &[Row], k: usize, d: &Diag, w: &Words) -> Vec<Try> {
    let mut out: Vec<Try> = Vec::new();
    let raw = rows[k].text.clone();
    let hl = d.hl.clone().unwrap_or_default().to_lowercase();
    let unknown = d.msg.contains("never given a value") || d.msg.starts_with("I don't know") || d.msg.contains("only gets its value on line") || d.msg.contains("no value yet");
    // its own answer first
    if let Some(now) = instead(&raw, d) {
        let quote = d.swap.as_ref().map_or(false, |s| s.starts_with('"')) && d.instead.is_none();
        out.push(Try { edits: vec![Edit::Set(k, format!("{}{}", gap(&raw), now))], cost: if quote { 4.2 } else if unknown && d.instead.is_none() { 2.95 } else if d.msg.contains("quote mark") { 3.3 } else if unknown || d.msg.contains("has no part called") { 2.4 } else if raw.contains("((") && d.msg.contains("missing its closing") { 2.9 } else { 1.8 }, both: false, guess: quote });
    }
    // only somebody who has the file can put that right
    if d.msg.starts_with("I can't find a Lakerek file") || d.msg.starts_with("I can't find the file") {
        return out;
    }
    // apge "Shop"    so none of the lines under it have a page
    if rows.iter().any(|r| r.text.trim() == "end page") && !rows.iter().any(|r| first_word(&r.text) == "page") {
        for (j, r) in rows.iter().enumerate().take(k + 1) {
            let t = r.text.trim_end();
            let f = first_word(t);
            let mix = |s: &str| { let mut v: Vec<char> = s.chars().collect(); v.sort(); v };
            if deep(t) == 0 && f.len() > 2 && !w.known(&f) && t.len() > f.len() + 1 && t.is_char_boundary(f.len()) && (lev(&f, "page") == 1 || mix(&f) == mix("page")) && !t[f.len()..].trim_start().starts_with(['=', '+', '-', '(']) {
                out.push(Try { edits: vec![Edit::Set(j, format!("page{}", &t[f.len()..]))], cost: 1.2, both: false, guess: false });
            }
        }
    }
    // button "Add", n += 1    with no page around it
    if d.msg.contains("this program has no page yet") {
        let end = (0..rows.len()).rev().find(|j| !rows[*j].text.trim().is_empty()).map_or(rows.len(), |j| j + 1);
        let end = (k + 1..end).find(|j| ["function", "test", "thing"].contains(&first_word(&rows[*j].text).as_str()) && deep(&rows[*j].text) == 0).unwrap_or(end);
        out.push(Try { edits: vec![Edit::Put(end, "end page".into()), Edit::Put(k, "page \"My page\"".into())], cost: 1.6, both: false, guess: false });
    }
    // null in a few places: all of them at once, because each one on its own leaves the others
    const NONE: [&str; 4] = ["null", "none", "nil", "undefined"];
    if NONE.contains(&hl.as_str()) && !w.made.contains(&hl) {
        let edits: Vec<Edit> = rows.iter().enumerate().filter_map(|(j, r)| {
            let code = split_comment(&r.text).0;
            let mut now = r.text.clone();
            let b = bits(code);
            if unsure(code, &b).is_some() {
                return None;
            }
            b.iter().filter(|x| x.k == K::Word && NONE.contains(&code[x.s..x.e].to_lowercase().as_str())).rev().for_each(|x| now.replace_range(x.s..x.e, "nothing"));
            (now != r.text).then_some(Edit::Set(j, now))
        }).collect();
        if edits.len() > 1 {
            out.push(Try { edits, cost: 1.3, both: false, guess: false });
        }
    }
    // thing pet      with its parts on the lines under it
    if d.msg.starts_with("Write `has` after the thing's name") {
        let mut z = k + 1;
        let mut names = Vec::new();
        while let Some(r) = rows.get(z) {
            let l = split_comment(&r.text).0.trim().trim_end_matches(',').to_string();
            if l.is_empty() || !l.split(',').all(|n| { let n = n.split('=').next().unwrap_or("").trim(); !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_') }) {
                break;
            }
            names.extend(l.split(',').map(|n| match n.split_once('=') { Some((n, v)) => format!("{} or {}", n.trim(), v.trim()), None => n.trim().to_string() }));
            z += 1;
        }
        if !names.is_empty() {
            z += rows.get(z).map_or(false, |r| first_word(&r.text) == "end") as usize;
            let mut edits = vec![Edit::Set(k, format!("{} has {}", split_comment(&raw).0.trim_end(), names.join(", ")))];
            edits.extend((k + 1..z).map(Edit::Cut));
            out.push(Try { edits, cost: 1.5, both: true, guess: false });
        }
    }
    // number = 5    is a word Lakerek needs itself, so the name changes everywhere
    if let (true, Some(now)) = (d.msg.contains("special Lakerek word, so it can't be"), &d.swap) {
        let edits: Vec<Edit> = rows.iter().enumerate().filter_map(|(j, r)| {
            let new = fix::rename(&r.text, &hl, now);
            (new != r.text).then(|| Edit::Set(j, new))
        }).collect();
        if !edits.is_empty() {
            out.push(Try { edits, cost: 1.5, both: true, guess: false });
        }
    }
    let here = first_word(&raw);
    // a block with no end, an end with no block, the wrong end
    if let Some((down, what)) = &d.close {
        out.push(Try { edits: vec![Edit::Put((k + down + 1).min(rows.len()), format!("{}end {}", gap(&raw), what))], cost: 1.5, both: false, guess: false });
    }
    let open = d.msg.contains("` never ends.") || d.msg.contains("to finish with `end function`");
    if open || here.starts_with("end") || d.msg.contains("not inside") {
        let what = if d.msg.contains("to finish with") { "function".to_string() } else { d.msg.split('`').nth(1).unwrap_or("").to_string() };
        if open {
            // a few blocks with no end:  how far to the right the lines are shows where each one stops
            let mut miss: Vec<(usize, usize, &str)> = Vec::new();
            for j in 0..rows.len() {
                let (Some(what), at) = (opens(&rows[j].text), deep(&rows[j].text)) else { continue };
                let z = (j + 1..rows.len()).find(|z| !rows[*z].text.trim().is_empty() && deep(&rows[*z].text) <= at && !matches!(first_word(&rows[*z].text).as_str(), "else" | "elif" | "elseif" | "is" | "otherwise") && !rows[*z].text.trim().to_lowercase().starts_with("if it fail"));
                if z.map_or(true, |z| deep(&rows[z].text) < at || !first_word(&rows[z].text).starts_with("end")) {
                    miss.push((z.unwrap_or(rows.len()), at, what));
                }
            }
            if miss.len() > 1 && miss.len() < 30 {
                miss.sort_by(|a, b| (b.0, a.1).cmp(&(a.0, b.1)));
                out.push(Try { edits: miss.into_iter().map(|(z, at, what)| Edit::Put(z, format!("{}end {}", " ".repeat(at), what))).collect(), cost: 1.8, both: true, guess: false });
            }
            // the first line under it that isn't further to the right
            let z = (k + 1..rows.len()).find(|j| !rows[*j].text.trim().is_empty() && deep(&rows[*j].text) <= deep(&raw)).unwrap_or(rows.len());
            // the lines inside it aren't further to the right:  it goes on as long as its own name is used
            let flat = z == k + 1 && z < rows.len();
            if flat {
                let own: Vec<String> = bits(split_comment(&raw).0).iter().filter(|x| x.k == K::Word).map(|x| raw[x.s..x.e].to_lowercase()).skip(1).take_while(|n| n != "in" && n != "from").collect();
                let own = if what == "loop" { own.into_iter().next().filter(|n| w.made.contains(n) && n != "while" && n != "until") } else { None };
                // if ... else ... with nothing further to the right
                let other = if what == "if" { (z..rows.len()).take(6).find(|j| first_word(&rows[*j].text) == "else" && deep(&rows[*j].text) == deep(&raw)).filter(|j| j + 1 < rows.len()).map(|j| j + 1) } else { None };
                let last = own.and_then(|n| (z..rows.len()).take_while(|j| !rows[*j].text.trim().is_empty() && first_word(&rows[*j].text) != "function").filter(|j| bits(&rows[*j].text).iter().any(|x| x.k == K::Word && rows[*j].text[x.s..x.e].eq_ignore_ascii_case(&n)) || rows[*j].text.to_lowercase().contains(&format!("{{{}", n))).last());
                out.push(Try { edits: vec![Edit::Put(last.or(other).unwrap_or(z) + 1, format!("{}end {}", gap(&raw), what))], cost: 1.7, both: false, guess: last.is_none() });
            }
            out.push(Try { edits: vec![Edit::Put(z, format!("{}end {}", gap(&raw), what))], cost: if flat { 5.0 } else { 2.0 }, both: false, guess: false });
            if what == "try" {
                for j in (k + 1..rows.len()).filter(|j| deep(&rows[*j].text) == deep(&raw) && first_word(&rows[*j].text) == "if" && rows[*j].text.trim().to_lowercase().starts_with("if it") && rows[*j].text.trim() != "if it fails").take(1) {
                    out.push(Try { edits: vec![Edit::Set(j, format!("{}if it fails", gap(&raw)))], cost: 1.4, both: false, guess: false });
                }
            }
            // end lopo     edn loop     enn
            for j in (k + 1..rows.len()).filter(|j| *j < z + 1) {
                let f = first_word(&rows[j].text);
                let right = rows[j].text.trim() == format!("end {}", what);
                if deep(&rows[j].text) == deep(&raw) && !right && (f.starts_with("end") || lev(&f, "end") == 1 && f.len() > 1) {
                    out.push(Try { edits: vec![Edit::Set(j, format!("{}end {}", gap(&raw), what))], cost: 1.6, both: false, guess: false });
                }
            }
        }
        if here.starts_with("end") {
            // iflength(cart) = 0        functionhello name =        lopo names        the line that begins the block is the wrong one
            for j in (0..k).rev().filter(|j| deep(&rows[*j].text) == deep(&raw)).take(30) {
                let text = rows[j].text.trim_start();
                let f = first_word(text);
                if f.is_empty() || w.known(&f) {
                    continue;
                }
                for e in ["if", "loop", "function", "check", "test", "when", "page", "row", "card", "column", "button", "popup", "fold", "grid", "tabs"] {
                    let rest = f.strip_prefix(e).map(|r| r.trim_start_matches('_')).filter(|r| !r.is_empty());
                    let now = if let Some(r) = rest.filter(|_| f.is_ascii()) { format!("{} {}", e, &text[f.len() - r.len()..]) } else if text.len() > f.len() && lev(&f, e) == 1 && f.len() > 1 { format!("{}{}", e, &text[f.len()..]) } else { continue };
                    if (page_on() || ["if", "loop", "function", "check", "test", "when", "page"].contains(&e)) && opens(&now).is_some() {
                        out.push(Try { edits: vec![Edit::Set(j, format!("{}{}", gap(&rows[j].text), now))], cost: 1.8, both: false, guess: false });
                    }
                }
            }
            out.push(Try { edits: vec![Edit::Cut(k)], cost: if k > 0 && rows[..k].iter().rev().find(|r| !r.text.trim().is_empty()).map_or(false, |r| r.text.trim() == raw.trim() && deep(&r.text) == deep(&raw)) { 1.2 } else { 3.0 }, both: false, guess: false });
            for e in ["if", "loop", "function", "check", "try", "test", "when", "page", "row", "card", "column", "button", "popup", "fold", "grid"] {
                // the block above that starts just as far to the right
                let same = rows[..k].iter().rev().find(|r| !r.text.trim().is_empty() && deep(&r.text) <= deep(&raw) && !matches!(first_word(&r.text).as_str(), "else" | "is" | "otherwise")).and_then(|r| opens(&r.text));
                if opens_ever(rows, e) && raw.trim() != format!("end {}", e) {
                    out.push(Try { edits: vec![Edit::Set(k, format!("{}end {}", gap(&raw), e))], cost: if same == Some(e) { 1.6 } else { 3.6 }, both: false, guess: false });
                }
            }
        }
        // a block above that has no end of its own:  its lines show where it stops
        for j in (0..k.min(rows.len())).rev().take(60) {
            let Some(what) = opens(&rows[j].text) else { continue };
            let z = (j + 1..rows.len()).find(|z| !rows[*z].text.trim().is_empty() && deep(&rows[*z].text) <= deep(&rows[j].text) && !matches!(first_word(&rows[*z].text).as_str(), "else" | "is" | "otherwise")).unwrap_or(rows.len());
            if z <= k + 1 && rows.get(z).map_or(true, |r| !(deep(&r.text) == deep(&rows[j].text) && r.text.trim().starts_with("end"))) {
                out.push(Try { edits: vec![Edit::Put(z, format!("{}end {}", gap(&rows[j].text), what))], cost: if here.starts_with("end") && here != "end" { 2.6 } else { 1.7 }, both: false, guess: false });
            }
        }
    }
    // print(total)  above  total = 5
    if let Some(at) = d.msg.split("gets its value on line ").nth(1).and_then(|x| x.trim_end_matches('.').parse::<usize>().ok()) {
        if at > k + 1 && at <= rows.len() && opens(&rows[at - 1].text).is_none() && deep(&rows[at - 1].text) == 0 {
            out.push(Try { edits: vec![Edit::Move(at - 1, k)], cost: 2.6, both: false, guess: true });
        }
    }
    // the same end twice, a bit further up
    if here.starts_with("end") {
        for j in (1..k).rev().take(80) {
            if first_word(&rows[j].text) == "end" && rows[j].text.trim_end() == rows[j - 1].text.trim_end() {
                out.push(Try { edits: vec![Edit::Cut(j)], cost: 1.1, both: false, guess: false });
                break;
            }
        }
    }
    let code = split_comment(&raw).0.trim_end();
    // fixed cave =       with its list on the lines under it
    let under = rows.get(k + 1).map_or("", |r| split_comment(&r.text).0.trim_end());
    if code.ends_with('=') && (under.ends_with(',') || under.trim().starts_with('"')) {
        out.push(Try { edits: vec![Edit::Set(k, format!("{} [", code))], cost: 1.9, both: false, guess: false });
    }
    if d.msg.starts_with("There's a comma missing before") {
        if let Some(j) = (0..k).rev().find(|j| !split_comment(&rows[*j].text).0.trim().is_empty()) {
            let a = split_comment(&rows[j].text).0.trim_end();
            if !a.ends_with([',', '[', '(']) {
                out.push(Try { edits: vec![Edit::Set(j, format!("{},{}", a, &rows[j].text[a.len()..]))], cost: 1.5, both: false, guess: false });
            }
        }
    }
    // a line of a list without its comma
    if code.ends_with(['[', '(', ',']) {
        for j in k + 1..rows.len().min(k + 400) {
            let (a, b) = (split_comment(&rows[j].text).0.trim_end(), rows.get(j + 1).map_or("", |r| split_comment(&r.text).0.trim()));
            if a.trim().starts_with([']', ')']) || a.is_empty() || b.is_empty() {
                break;
            }
            if !a.ends_with([',', '[', '(']) && !b.starts_with([']', ')']) {
                out.push(Try { edits: vec![Edit::Set(j, format!("{},{}", a, &rows[j].text[a.len()..]))], cost: 2.0, both: false, guess: false });
                break;
            }
        }
    }
    line_tries(rows, k, d, w, 0.0, &mut out);
    // `good` needs 2 inputs but got 3:  or the comma is missing where the thing was made
    if let Some(n) = d.msg.strip_prefix('`').and_then(|m| m.split_once("` needs ").or_else(|| m.split_once("` has no input"))).map(|x| x.0.to_lowercase()) {
        for j in 0..rows.len() {
            let mut t = rows[j].text.trim().to_lowercase();
            t = t.split_whitespace().take(2).collect::<Vec<_>>().join(" ");
            if j != k && (t == format!("thing {}", n) || t == format!("function {}", n)) {
                line_tries(rows, j, d, w, 0.3, &mut out);
            }
        }
    }
    // a list over many lines, with one  ]  too many at its end
    if d.msg.contains("`[`") || d.msg.contains("`(`") {
        for j in (k + 1..rows.len()).take(200).filter(|j| rows[*j].text.contains("]]") || rows[*j].text.contains("))")).take(6) {
            let t = &rows[j].text;
            for two in ["]]", "))"] {
                if let Some(p) = t.find(two) {
                    out.push(Try { edits: vec![Edit::Set(j, format!("{}{}", &t[..p], &t[p + 1..]))], cost: 2.4, both: false, guess: false });
                }
            }
        }
    }
    // the `[` of a long list can be a few lines up, and the real mistake can be at the end of the line above
    if !unknown {
        if let Some(j) = (0..k).rev().find(|j| !split_comment(&rows[*j].text).0.trim().is_empty()) {
            line_tries(rows, j, d, w, 1.2, &mut out);
        }
    }
    // a line that starts with a word nobody knows can be behind a mistake anywhere:  pgae "Shop"
    for (j, r) in rows.iter().enumerate().filter(|x| x.0 != k) {
        let f = first_word(&r.text);
        if f.len() > 2 && !w.known(&f) && w.own.get(&f) == Some(&1) && r.text.trim_start().starts_with(|c: char| c.is_alphabetic()) {
            if let Some((now, far)) = w.near(&f, true, false, false).into_iter().find(|x| key_words().any(|k| k == x.0)) {
                let g = deep(&r.text);
                out.push(Try { edits: vec![Edit::Set(j, format!("{}{}{}", &r.text[..g], now, &r.text[g + f.len()..]))], cost: 1.9 + far * 0.6, both: false, guess: false });
            }
        }
    }
    // a name that's made and never used, and one like it that's used and never made:  scroe = 0  then  score += 1
    let lost: Vec<&String> = w.own.keys().filter(|n| n.len() > 2 && !w.well.contains(*n) && !w.calls.contains(*n) && !key_words().any(|k| k == n.as_str())).collect();
    for (j, r) in rows.iter().enumerate() {
        let b = bits(split_comment(&r.text).0);
        for x in b.iter().filter(|x| x.k == K::Word) {
            let was = r.text[x.s..x.e].to_lowercase();
            if w.own.get(&was) != Some(&1) || !w.made.contains(&was) || was.len() < 3 {
                continue;
            }
            for n in &lost {
                let far = lev(&was, n);
                if far <= 1 + (n.len() > 7) as usize || was.replace('_', "") == n.replace('_', "") {
                    let sure = plain_word(n) as i32 - plain_word(&was) as i32 + (w.own[*n] > 1) as i32;
                    out.push(Try { edits: vec![Edit::Set(j, format!("{}{}{}", &r.text[..x.s], n, &r.text[x.e..]))], cost: 1.7 - sure as f64 * if sure < 0 { 0.7 } else { 0.25 } + far as f64 * 0.1, both: true, guess: false });
                }
            }
        }
        // import randoom
        let code = split_comment(&r.text).0.trim();
        if code.starts_with("import ") && !code.contains('"') {
            let was = code[7..].trim().split(' ').next().unwrap_or("").to_lowercase();
            const PY: &[&str] = &["random", "math", "time", "datetime", "json", "os", "sys", "re", "numpy", "pandas", "requests", "statistics", "string", "collections", "itertools", "calendar", "csv", "turtle", "tkinter", "pygame", "matplotlib", "sqlite3", "pathlib", "decimal", "fractions", "secrets", "hashlib", "base64", "textwrap"];
            if !PY.contains(&was.as_str()) {
                for m in PY.iter().filter(|m| was.len() > 2 && lev(&was, m) <= 1 + (m.len() > 5) as usize) {
                    out.push(Try { edits: vec![Edit::Set(j, r.text.replacen(&was, m, 1))], cost: 1.8 + lev(&was, m) as f64 * 0.3, both: false, guess: false });
                }
            }
        }
    }
    // scroe = 0   and then   score += 1
    if (unknown || d.msg.contains("has no part called") || d.msg.contains("has no function called")) && !hl.is_empty() {
        for (j, r) in rows.iter().enumerate().filter(|x| x.0 != k) {
            let code = split_comment(&r.text).0;
            let b = bits(code);
            let (Some(a), z) = (b.first(), b.get(1)) else { continue };
            let one = code[a.s..a.e].to_lowercase();
            // functino size x = ...
            if a.k == K::Word && z.map_or(false, |z| code[z.s..z.e].to_lowercase() == hl) && !w.known(&one) {
                for (now, far) in w.near(&one, true, false, false).into_iter().filter(|x| key_words().any(|k| k == x.0)) {
                    out.push(Try { edits: vec![Edit::Set(j, format!("{}{}{}", &r.text[..a.s], now, &r.text[a.e..]))], cost: 1.6 + far * 0.6, both: false, guess: false });
                }
            }
            // function open_shopmoney =      livevotes = 0
            for x in b.iter().filter(|x| x.k == K::Word) {
                let was = code[x.s..x.e].to_lowercase();
                if w.own.get(&was) == Some(&1) && was.len() > hl.len() {
                    for p in was.find(&hl).into_iter().map(|p| if p == 0 { hl.len() } else { p }).filter(|p| was.starts_with(&hl) || (*p + hl.len() == was.len() && w.known(&was[..*p]))) {
                        out.push(Try { edits: vec![Edit::Set(j, format!("{} {}", &r.text[..x.s + p], &r.text[x.s + p..]))], cost: 2.2, both: false, guess: false });
                    }
                }
            }
        }
        for (j, r) in rows.iter().enumerate().filter(|x| x.0 != k) {
            let (code, note) = (split_comment(&r.text).0, "");
            let _ = note;
            for b in bits(code).iter().filter(|b| b.k == K::Word) {
                let was = code[b.s..b.e].to_lowercase();
                if was != hl && w.own.get(&was) == Some(&1) && !w.calls.contains(&was) && lev(&was, &hl) <= 1 + (hl.len() > 7) as usize && was.len().min(hl.len()) > 2 && (w.own.get(&hl).map_or(0, |n| *n) >= 2 || plain_word(&hl) && !plain_word(&was)) {
                    out.push(Try { edits: vec![Edit::Set(j, format!("{}{}{}", &r.text[..b.s], hl, &r.text[b.e..]))], cost: if plain_word(&hl) && !plain_word(&was) { 1.6 } else { 1.9 } + lev(&was, &hl) as f64 * 0.5 + if plain_word(&was) { 0.8 } else { 0.0 }, both: false, guess: false });
                }
            }
        }
        // the last way out: give it a value
        let mut top = k;
        while top > 0 && (deep(&rows[top].text) > 0 || rows[top].text.trim().is_empty() || matches!(first_word(&rows[top].text).as_str(), "else" | "end")) {
            top -= 1;
        }
        if d.msg.contains("never given a value") && hl.chars().all(|c| c.is_alphanumeric() || c == '_') {
            for (v, more) in [("0", 0.0), ("\"\"", 0.05), ("[]", 0.1), ("no", 0.15)] {
                out.push(Try { edits: vec![Edit::Put(top, format!("{} = {}", hl, v))], cost: 7.0 + more + if hl.starts_with("is_") || hl.starts_with("show") { if v == "no" { -0.5 } else { 0.0 } } else { 0.0 }, both: false, guess: true });
            }
        }
    }
    out
}
fn round_open(l: &str) -> i64 {
    l.matches('(').count() as i64 - l.matches(')').count() as i64
}
fn opens_ever(rows: &[Row], what: &str) -> bool {
    rows.iter().any(|r| opens(&r.text) == Some(what))
}

// every small change to one line
fn line_tries(rows: &[Row], k: usize, d: &Diag, w: &Words, more: f64, out: &mut Vec<Try>) {
    let raw = &rows[k].text;
    let mut code = split_comment(raw).0.trim_end();
    // with a quote mark missing, the note at the end looks like more text
    if raw.matches('"').count() % 2 == 1 {
        if let Some(p) = raw.match_indices(" #").map(|x| x.0).find(|p| raw[..*p].matches('"').count() % 2 == 1) {
            code = raw[..p].trim_end();
        }
    }
    let above = rows[..k].iter().rev().map(|r| split_comment(&r.text).0.trim()).find(|l| !l.is_empty()).unwrap_or("");
    let goes_on = above.ends_with([',', '(', '[']);
    if code.trim().is_empty() || code.len() > 400 {
        return;
    }
    let tail = &raw[code.len()..];
    let b = bits(code);
    let hl = d.hl.clone().unwrap_or_default().to_lowercase();
    // "visit"", "  has two texts stuck together
    let stuck = |s: &str| { let b = bits(s); b.windows(2).any(|w| w[0].k == K::Text && w[1].k == K::Text && w[0].e == w[1].s) };
    let mut out2: Vec<Try> = Vec::new();
    let mut set = |s: String, cost: f64, guess: bool| {
        if cost > 9.0 || s.contains("= =") && !raw.contains("= =") {
            return;
        }
        if split_comment(&s).0.trim().is_empty() {
            return; // that only turns the line into a note
        }
        // page = "My site"   isn't what `page "My site"` was for
        if b.len() > 1 && b[0].k == K::Word && !raw.contains('=') {
            let f = code[b[0].s..b[0].e].to_lowercase();
            if s[b[0].e.min(s.len())..].trim_start().starts_with('=') && (PAGE_BLOCKS.contains(&f.as_str()) || PAGE_WORDS.contains(&f.as_str()) || ["test", "thing", "function", "loop", "if", "check", "when", "window"].contains(&f.as_str())) {
                return;
            }
        }
        // "My site"   on its own does nothing, so that only hides the mistake
        if !goes_on && b.len() > 1 && matches!(&bits(split_comment(&s).0)[..], [x] if x.k == K::Text) {
            return;
        }
        let stuck_n = stuck(&s) as u8; out.push(Try { edits: vec![Edit::Set(k, s + tail)], cost: cost + more + 0.8 * stuck_n as f64, both: false, guess }) };
    let s = |i: usize| b.get(i).map_or("", |x: &Bit| &code[x.s..x.e]);
    let low = |i: usize| s(i).to_lowercase();
    let word = |i: usize| b.get(i).map_or(false, |x| x.k == K::Word);
    // words, in the line and in the { } of its texts
    let mut spots: Vec<(usize, usize, bool, bool, bool)> = Vec::new(); // from, to, first, called, after a dot
    let from = unsure(code, &b);
    for (i, x) in b.iter().enumerate() {
        if x.k == K::Word && !sure(&b, i, from, code) || x.k == K::Text && from.is_some() {
            continue; // its quote marks come first
        }
        if x.k == K::Word {
            spots.push((x.s, x.e, i == 0 && !goes_on, s(i + 1) == "(", i > 0 && s(i - 1) == "."));
        } else if x.k == K::Text && code[x.s..].starts_with('"') {
            let t = &code[x.s..x.e];
            for (p, _) in t.match_indices('{') {
                let inner = t[p + 1..].split('}').next().unwrap_or("");
                let ib = bits(inner);
                for (j, y) in ib.iter().enumerate().filter(|y| y.1.k == K::Word) {
                    let from = x.s + p + 1;
                    spots.push((from + y.s, from + y.e, false, ib.get(j + 1).map_or(false, |z| &inner[z.s..z.e] == "("), j > 0 && &inner[ib[j - 1].s..ib[j - 1].e] == "."));
                }
            }
        }
    }
    for (a, z, first, called, dotted) in &spots {
        let was = code[*a..*z].to_lowercase();
        let only = w.own.get(&was).copied().unwrap_or(0) < 2;
        let strange = !w.known(&was) || was == hl;
        if !strange && !only {
            continue;
        }
        // text "Price: " + price     nothing wrong with `text`
        let fine = *first && (was != hl || page_on()) && (PAGE_WORDS.contains(&was.as_str()) || PAGE_BLOCKS.contains(&was.as_str()) || key_words().any(|k| k == was));
        for (now, far) in w.near(&was, *first, *called, *dotted) {
            if fine {
                break;
            }
            // these only start a line that's all the way to the left
            let far = far + if *first && deep(code) > 0 && ["test", "thing", "function", "page"].contains(&now.as_str()) { 1.0 } else { 0.0 };
            set(format!("{}{}{}", &code[..*a], now, &code[*z..]), 2.0 + far * 0.9 + if strange { 0.0 } else { 1.0 } + if was == hl { -0.3 } else { 0.0 } + if code[*a..].starts_with(|c: char| c.is_uppercase()) && !*first && !*called && !dotted { 1.3 } else { 0.0 } + if code[*z..].starts_with('"') { 1.0 } else { 0.0 }, false);
        }
        // endloop   loopnames   elseif
        let outside = b.iter().any(|x| x.s == *a);
        for p in 1..was.len() {
            if !was.is_char_boundary(p) || !outside {
                continue;
            }
            let (l, r) = (&was[..p], &was[p..]);
            let r = r.trim_start_matches('_');
            let num = !r.is_empty() && r.chars().all(|c| c.is_ascii_digit());
            let fits = |x: &str| (w.known(x) || w.own.contains_key(x)) && (x.len() > 1 || w.own.contains_key(x)) || x.len() == 1 && ["pressed", "tapped"].iter().any(|k| was.starts_with(k) && was.len() == k.len() + 1);
            if fits(l) && (num || fits(r)) {
                set(format!("{}{} {}{}", &code[..*a], &code[*a..*a + p], &code[*z - r.len()..*z], &code[*z..]), 2.3 + if l.len() < 3 { 0.5 } else { 0.0 } + if strange { 0.0 } else { 2.0 }, false);
                set(format!("{}{}({}{}", &code[..*a], &code[*a..*a + p], &code[*z - r.len()..*z], &code[*z..]), 3.2, false);
            }
            // print x4]
            if num && code.matches('[').count() < code.matches(']').count() {
                set(format!("{}{}[{}{}", &code[..*a], &code[*a..*a + p], &code[*z - r.len()..*z], &code[*z..]), 2.7, false);
            }
            // random.randint1, 6)
            if num && round_open(code) < 0 {
                set(format!("{}{}({}{}", &code[..*a], &code[*a..*a + p], &code[*z - r.len()..*z], &code[*z..]), 2.9, false);
            }
            // printx)   the ( went missing
            if fits(l) && w.calls.contains(l) && !r.is_empty() {
                set(format!("{}{}({}{}", &code[..*a], &code[*a..*a + p], &code[*z - r.len()..*z], &code[*z..]), 3.4, false);
            }
        }
        // the quote marks went missing
        if !w.made.contains(&was) && !dotted && !["nothing", "null", "none", "nil", "undefined"].contains(&was.as_str()) && b.iter().any(|x| x.s == *a) {
            let i = b.iter().position(|x| x.s == *a).unwrap();
            let shown = i > 0 && (low(0) == "text" || low(0) == "title" || low(0) == "button" || low(0) == "notice" || low(i - 1) == "(" && low(i.saturating_sub(2)) == "print") && (i < 3 || low(i - 1) == "(" && s(i + 1) == ")");
            let name = code[*a..].starts_with(|c: char| c.is_uppercase());
            // "Price: " + price     is a name that's missing, not words
            let sum = !name && (s(i + 1) == "+" || i > 0 && s(i - 1) == "+");
            let off = if sum { -9.0 } else if name { 1.2 } else if shown { 0.8 } else { 0.0 };
            set(format!("{}\"{}\"{}", &code[..*a], &code[*a..*z], &code[*z..]), if *first { 7.0 } else { 3.9 - off } + if w.known(&was) { 1.2 } else { 0.0 }, w.known(&was) || !name && (s(i + 1) == "+" || i > 0 && s(i - 1) == "+"));
            // ...from around a few words
            let mut j = i;
            while word(j + 1) || b.get(j + 1).map_or(false, |x| x.k == K::Num) || ["!", "?", "'", "."].contains(&s(j + 1)) {
                j += 1;
                set(format!("{}\"{}\"{}", &code[..*a], &code[*a..b[j].e], &code[b[j].e..]), if *first { 7.0 } else { 4.3 - off } - if !word(j + 1) { 0.2 } else { 0.0 }, false);
            }
        }
    }
    // a = 5 b = 6    is two lines
    if low(1) == "=" && low(0) != "if" {
        for i in 3..b.len().saturating_sub(1) {
            if word(i) && s(i + 1) == "=" && ![",", ".", "+", "-", "*", "/", "and", "or", "not"].contains(&s(i - 1)) && round_open(&code[..b[i].s]) == 0 {
                out2.push(Try { edits: vec![Edit::Set(k, code[..b[i].s].trim_end().to_string()), Edit::Put(k + 1, format!("{}{}", gap(code), &code[b[i].s..]) + tail)], cost: 2.0 + more, both: false, guess: false });
            }
        }
    }
    // if x > 3, print("a")     with its  else print("b")  on the next line
    if low(0) == "else" && b.len() > 1 && low(1) != "if" && k > 0 {
        let up = split_comment(&rows[k - 1].text).0.trim_end().to_string();
        if first_word(&up) == "if" && deep(&up) == deep(code) && top_comma(&up) {
            let rest = code[b[1].s..].trim_start_matches(',').trim();
            out2.push(Try { edits: vec![Edit::Set(k - 1, format!("{} else {}", up, rest)), Edit::Cut(k)], cost: 1.4, both: false, guess: false });
        }
    }
    // if x > 3 and         with the rest of the check on the next line
    if b.len() > 3 && ["and", "or"].contains(&low(b.len() - 1).as_str()) && k + 1 < rows.len() && !rows[k + 1].text.trim().is_empty() {
        out2.push(Try { edits: vec![Edit::Set(k, format!("{} {}", code, split_comment(&rows[k + 1].text).0.trim())), Edit::Cut(k + 1)], cost: 2.0 + more, both: false, guess: false });
    }
    // if x > 3 and
    if b.len() > 3 && ["and", "or"].contains(&low(b.len() - 1).as_str()) {
        out2.push(Try { edits: vec![Edit::Set(k, code[..b[b.len() - 1].s].trim_end().to_string() + tail)], cost: 3.0 + more, both: false, guess: true });
    }
    // print("a")print("b")    is two lines
    for i in 1..b.len() {
        if word(i) && s(i - 1) == ")" && w.calls.contains(&low(i)) && s(i + 1) == "(" && round_open(&code[..b[i].s]) == 0 && round_open(code) == 0 {
            out2.push(Try { edits: vec![Edit::Set(k, code[..b[i].s].trim_end().to_string()), Edit::Put(k + 1, format!("{}{}", gap(code), &code[b[i].s..]) + tail)], cost: 2.2 + more, both: false, guess: false });
        }
    }
    // , console.log(i)
    for (was, now) in [("console.log(", "print("), ("system.out.println(", "print("), ("len(", "length("), ("str(", "text("), ("elif ", "else if "), ("null", "\"\""), (" == ", " = "), ("math.floor(", "floor("), ("math.random(", "random("), ("append(", "add("), (" is not equal to ", " is not ")] {
        let l = code.to_lowercase();
        for (p, _) in l.match_indices(was).filter(|x| l.len() == code.len() && from.map_or(true, |q| x.0 < q) && !b.iter().any(|t| t.k == K::Text && t.s < x.0 && x.0 < t.e) && !l[..x.0].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.')) {
            set(format!("{}{}{}", &code[..p], now, &code[p + was.len()..]), 2.0, false);
        }
    }
    // print(count item)
    if d.msg.contains("two names next to each other") {
        for i in 1..b.len() {
            if word(i) && word(i - 1) && round_open(&code[..b[i].s]) > 0 && [i, i - 1].iter().all(|j| w.known(&low(*j)) && !key_words().any(|k| k == low(*j)) || ["count", "item"].contains(&low(*j).as_str())) {
                set(format!("{}, {}", &code[..b[i - 1].e], &code[b[i].s..]), 2.2, false);
            }
        }
    }
    // add nameto names
    if d.msg.contains("needs the little word") {
        for (i, x) in b.iter().enumerate().skip(1).filter(|(i, x)| x.k == K::Word && !w.known(&low(*i))) {
            for l in ["to", "from", "in"] {
                if low(i).strip_suffix(l).map_or(false, |r| w.known(r)) {
                    set(format!("{} {}", &code[..x.e - l.len()], &code[x.e - l.len()..]), 1.3, false);
                }
            }
        }
    }
    // print(names 2])
    if code.matches('[').count() < code.matches(']').count() {
        for i in 1..b.len().saturating_sub(1) {
            if s(i + 1) == "]" && b[i - 1].k == K::Word && matches!(b[i].k, K::Num | K::Word | K::Text) && b[i - 1].e < b[i].s {
                set(format!("{}[{}", &code[..b[i - 1].e], &code[b[i].s..]), 2.5, false);
            }
        }
    }
    // return None        if found is null
    for (i, x) in b.iter().enumerate().filter(|(i, x)| x.k == K::Word && ["null", "none", "nil", "undefined"].contains(&low(*i).as_str()) && !w.made.contains(&low(*i))) {
        set(format!("{}nothing{}", &code[..x.s], &code[x.e..]), 1.2, false);
        if low(0) == "return" && i == 1 && b.len() == 2 {
            set(code[..x.s].trim_end().to_string(), 1.4, false);
        }
    }
    if low(0) == "if" && b.len() == 2 && (low(1).starts_with("itf") || low(1).starts_with("it_f")) || b.len() < 4 && low(0).starts_with("ifit") {
        set(format!("{}if it fails", gap(code)), 1.0, false);
    }
    if low(0) == "if" && low(1) == "it" && b.len() < 4 {
        set(format!("{}if it fails", gap(code)), 1.5, false);
    }
    // quote marks: one too many, or one too few
    for (p, _) in code.match_indices('"') {
        if code.matches('"').count() % 2 == 1 && !code[..p].ends_with('"') && !code[p + 1..].starts_with('"') {
            set(format!("{}\"{}", &code[..p], &code[p..]), if code[p + 1..].trim_start().starts_with([')', ',', ']']) || code[p + 1..].trim().is_empty() { 3.0 } else { 3.6 }, false);
        }
    }
    let quotes = code.matches('"').count() % 2;
    for (p, _) in code.match_indices("\"\"") {
        // name = "", ...    is an empty text, and not one quote mark too many
        let empty = code[..p].trim_end().ends_with(['=', '(', ',', '[', '+']) && (code[p + 2..].trim_start().is_empty() || code[p + 2..].trim_start().starts_with([',', ')', ']', '+']));
        set(format!("{}{}", &code[..p], &code[p + 1..]), if quotes == 1 { 1.9 } else { 3.3 } + if empty { 0.7 } else { 0.0 }, false);
    }
    if quotes == 1 {
        let lead = spots.iter().filter(|x| !x.4 && !w.known(&code[x.0..x.1].to_lowercase())).find_map(|x| {
            let (now, far) = w.near(&code[x.0..x.1].to_lowercase(), x.2, x.3, false).into_iter().next().filter(|n| n.1 < 1.9)?;
            Some((x.0, x.1, now, far))
        });
        let c: Vec<(usize, char)> = code.char_indices().collect();
        let wordy = |x: char| x.is_alphanumeric() || "_{}!?.'".contains(x);
        for i in 0..=c.len() {
            let p = c.get(i).map_or(code.len(), |x| x.0);
            let (l, r) = (if i > 0 { Some(c[i - 1].1) } else { None }, c.get(i).map(|x| x.1));
            let start = r.map_or(false, |r| wordy(r) || "/#@".contains(r) && l == Some(' ')) && l.map_or(false, |l| !wordy(l) && !("/#@".contains(l)));
            let end = l.map_or(false, |l| !l.is_whitespace() && l != '"' && !",+=([".contains(l)) && r.map_or(true, |r| r == ' ' || ",)]+=".contains(r));
            let (pre, post) = (code[..p].trim_end(), code[p..].trim_start());
            let good = |t: &str| {
                // the word after a finished text is a look:  text "You win!" green
                let n = t.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("").to_lowercase();
                t.is_empty() || t.starts_with([')', ',', ']', '+', '=']) || ["then", "else", "to", "from", "red", "green", "blue", "yellow", "orange", "purple", "pink", "white", "black", "gray", "cyan", "brown", "sky", "gold", "hidden", "bold"].contains(&n.as_str()) || LOOKS.contains(&n.as_str())
            };
            let opening = pre.matches('"').count() % 2 == 0;
            // " and " + name     with its space
            let spaced = !opening && l == Some(' ') && r.map_or(false, |r| "+,)".contains(r)) && pre.rsplit('"').next().map_or(false, |t| t.starts_with(' '));
            if opening && !start || !opening && !end && !spaced {
                continue;
            }
            let cramped = !opening && !spaced && pre.rsplit('"').next().map_or(false, |t| t.starts_with(' ')) && r == Some(' ');
            let k = if opening { if pre.ends_with(['(', ',', '=', '[', '+']) || !pre.trim().contains(' ') { 2.7 } else { 3.2 } } else if good(post) { 2.7 } else { 3.4 };
            // textbox note Note"
            let k = k - if opening && r.map_or(false, |r| r.is_uppercase()) && !pre.ends_with('"') { 0.4 } else { 0.0 };
            let new = format!("{}\"{}", &code[..p], &code[p..]);
            // "next year u will be, age + 1"  has a name of the program in it
            let nb = bits(&new);
            let mut ate = 0.0;
            for x in nb.iter().filter(|x| x.k == K::Text) {
                let t = &new[x.s..x.e];
                let ends = |n: Option<&str>| n.map_or(false, |n| w.made.contains(&n.to_lowercase()) || w.own.get(&n.to_lowercase()).map_or(false, |k| *k > 1));
                let ch = |c: char| !c.is_alphanumeric() && c != '_';
                if t.match_indices([',', '+']).any(|(q, _)| ends(t[q + 1..].trim_start().split(ch).next()) || ends(t[..q].trim_end().rsplit(ch).next())) {
                    ate += 0.6;
                }
                if t.matches('(').count() != t.matches(')').count() || t.contains("\" + ") || t.contains(" + ") {
                    ate += 0.7;
                }
                if t[1..].trim_start().starts_with([',', ')', '+']) && t.len() > 3 {
                    ate += 0.7;
                }
                // print(ages Sam")
                let mut two = t.trim_matches('"').splitn(2, ' ');
                if let (Some(a), Some(_)) = (two.next(), two.next()) {
                    ate += if w.made.contains(a) && a.chars().all(|c| c.is_alphanumeric() || c == '_') || a.parse::<f64>().is_ok() { 0.4 } else { 0.0 };
                }
            }
            // hello""    the missing one goes in front of the word
            if nb.windows(2).any(|x| x[0].k == K::Word && x[1].k == K::Text && x[0].e == x[1].s && &new[x[1].s..x[1].e] == "\"\"") {
                ate += 1.2;
            }
            if opening && r.map_or(false, |r| r.is_alphanumeric()) && pre.ends_with('(') && code[p..].split('"').next().map_or(false, |t| !t.is_empty() && t.chars().all(|c| c.is_alphanumeric())) {
                ate -= 0.4;
            }
            let looks = !opening && post.is_empty() && pre.rsplit(' ').next().map_or(false, |n| LOOKS.contains(&n) || ["red", "green", "blue", "yellow", "orange", "purple", "pink", "white", "black", "gray", "hidden"].contains(&n));
            let cost = k + ate + if cramped { 0.2 } else { 0.0 } + if looks { 0.6 } else { 0.0 };
            // prnt("hello)    the word in front of the text is misspelled too
            if let Some((a, z, now, far)) = lead.as_ref().filter(|x| x.1 <= p) {
                set(format!("{}{}{}", &new[..*a], now, &new[*z..]), cost + 0.6 + far * 0.4, false);
            }
            set(new, cost, false);
        }
        // join(names, , ")
        for (p, _) in code.match_indices('"') {
            if let Some(l) = code[..p].trim_end().strip_suffix(',').filter(|l| l.trim_end().ends_with(',')) {
                set(format!("{}\"{}", l, &code[l.len()..]), 2.0, false);
            }
        }
        // split(t, ,")
        for (p, _) in code.match_indices('"') {
            let sign = code[..p].trim_end_matches(|c: char| c.is_ascii_punctuation() && c != '"' && c != '(');
            if sign.len() < p {
                set(format!("{}\"{}", sign, &code[sign.len()..]), 3.0, false);
            }
        }
        for (p, _) in code.match_indices('"') {
            set(format!("{}{}", &code[..p], &code[p + 1..]), 3.3, false);
        }
    }
    // order = burger pizza fries    a few of the program's names in a row
    let mut i = 0;
    while i < b.len() {
        let mut j = i;
        while word(j) && w.made.contains(&low(j)) && word(j + 1) && w.made.contains(&low(j + 1)) {
            j += 1;
        }
        let sum = j > i && i > 0 && j + 1 == b.len() && ["=", "=="].contains(&s(i - 1)) && ["if", "else"].contains(&low(0).as_str());
        if j > i + 1 && i > 0 || sum {
            let all = (i..=j).map(|x| s(x)).collect::<Vec<_>>().join(" + ");
            set(format!("{}{}{}", &code[..b[i].s], all, &code[b[j].e..]), 2.4, true);
        }
        i = j + 1;
    }
    // my name -> my_name       end  if
    for i in 0..b.len().saturating_sub(1) {
        if word(i) && word(i + 1) {
            for j in ["_", ""] {
                let both = format!("{}{}{}", low(i), j, low(i + 1));
                if w.known(&both) {
                    set(format!("{}{}{}", &code[..b[i].s], both, &code[b[i + 1].e..]), 2.4, false);
                }
            }
        }
    }
    // a sign that's there twice, or shouldn't be
    for i in 0..b.len() {
        let x = b[i];
        if x.k != K::Sign && x.k != K::Text {
            continue;
        }
        let t = s(i);
        if t == "\"\"" && (i + 1 < b.len() && b[i + 1].s == x.e || i > 0 && b[i - 1].e == x.s) {
            set(format!("{}\"{}", &code[..x.s], &code[x.e..]), 2.0, false);
        }
        if x.k == K::Text {
            // "hello""   the middle of three quote marks
            continue;
        }
        let twice = i > 0 && s(i - 1) == t || s(i + 1) == t;
        // x[1:2]   without its sign would be  x[12]
        if i > 0 && i + 1 < b.len() && b[i - 1].e == x.s && b[i + 1].s == x.e && matches!((b[i - 1].k, b[i + 1].k), (K::Word | K::Num, K::Word | K::Num)) && t != "." {
            continue;
        }
        // total + = 5
        if s(i + 1) == "=" && ["+", "-", "*", "/", "<", ">", "!"].contains(&t) && i > 0 {
            set(format!("{}{}", &code[..x.e], &code[b[i + 1].s..]), 1.8, false);
        }
        // button "Buy" (red)
        if t == "(" && s(i + 2) == ")" && word(i + 1) && i > 0 && b[i - 1].k == K::Text {
            set(format!("{}{}{}", &code[..x.s], s(i + 1), &code[b[i + 2].e..]), if key_words().any(|k| k == low(i + 1)) { 1.3 } else { 2.4 }, false);
        }
        let cut = format!("{}{}", &code[..x.s], &code[x.e..]);
        let bare = t == ")" && b[..i].windows(2).any(|y| y[0].k == K::Word && y[1].k == K::Text && y[0].e == y[1].s && w.calls.contains(&code[y[0].s..y[0].e].to_lowercase()));
        set(cut, if bare { 4.4 } else if twice { 2.1 } else if t == "\"" { 3.3 } else { 3.6 }, false);
        for (was, nows) in [("[", "("), ("]", ")"), ("(", "["), (")", "]"), ("{", "("), ("}", ")"), (".", ","), (",", "."), (":", "="), (";", ","), ("==", "="), ("=", "=="), ("-", "="), ("=", "-"), ("-", "_")] {
            if t == was {
                set(format!("{}{}{}", &code[..x.s], nows, &code[x.e..]), 3.9, false);
            }
        }
        // "a" . "b"    from PHP
        if t == "." && i > 0 && quotes == 0 && s(i - 1) != "\"\"" && (b[i - 1].k == K::Text || b.get(i + 1).map_or(false, |x| x.k == K::Text)) {
            set(format!("{}+{}", &code[..x.s], &code[x.e..]), 2.0, false);
        }
        if t.len() == 2 && !twice {
            set(format!("{}{}{}", &code[..x.s], &t[..1], &code[x.e..]), 3.7, false);
        }
    }
    // a sign that's missing
    let count = |c: char| code.matches(c).count() as i64;
    let (round, square) = (count('(') - count(')'), count('[') - count(']'));
    for i in 0..=b.len() {
        let p = b.get(i).map_or(code.len(), |x| x.s);
        let back = if i > 0 { b[i - 1].e } else { p };
        let end = i == b.len();
        let before = if i > 0 { s(i - 1) } else { "" };
        for sign in [",", ")", "]", "(", "[", "=", "+", "."] {
            let near = |good: bool| if good { 0.0 } else { 1.0 };
            let cost = match sign {
                ")" => near(round > 0) + if end || code[p..].trim() == ")" { 2.9 } else if [",", ")", "]", "="].contains(&s(i)) || s(i) == "\"" { 3.2 } else { 3.7 },
                "]" => near(square > 0) + if end { 2.8 } else if [",", ")", "."].contains(&s(i)) { 3.1 } else { 3.7 },
                "(" => near(round < 0) + if i > 0 && word(i - 1) && (w.calls.contains(&low(i - 1)) || w.made.contains(&low(i - 1))) { 2.9 } else { 3.6 },
                "[" => near(square < 0) + if ["=", "(", ",", "in"].contains(&before) || i > 0 && word(i - 1) && w.made.contains(&low(i - 1)) { 2.9 } else { 3.6 },
                "," if ["if", "loop", "unless"].contains(&low(0).as_str()) && word(i) && ["print", "add", "return", "skip", "loopend", "say", "remove", "notice", "effect", "save", "wait"].contains(&low(i).as_str()) => 2.3,
                "," if ["if", "loop"].contains(&low(0).as_str()) && rows[k + 1..].iter().find(|r| !r.text.trim().is_empty()).map_or(false, |r| deep(&r.text) > deep(raw)) => 4.6,
                "," if i == 1 && word(0) => 4.6,
                "," => 3.0 + near(hl.is_empty() || low(i) == hl || low(i.wrapping_sub(1)) == hl) * 0.4 + if i == 0 || end { 2.0 } else { 0.0 },
                "=" => if end && ["function"].contains(&low(0).as_str()) { 1.6 } else if i == 1 && word(0) { if key_words().any(|k| k == low(0)) || w.calls.contains(&low(0)) || PAGE_WORDS.contains(&low(0).as_str()) || PAGE_BLOCKS.contains(&low(0).as_str()) { 7.0 } else { 3.4 } } else if s(i) == "(" && i > 0 && word(i - 1) { 7.5 } else { 4.4 },
                "+" => if end || i == 0 { continue } else { 3.6 - if before.ends_with(" \"") || s(i).starts_with("\" ") { 0.8 } else { 0.0 } + if b[i - 1].k == K::Text || b[i].k == K::Text { 0.0 } else { 0.9 } },
                _ => if i == 0 || end || !word(i) { continue } else { 4.0 },
            };
            // it goes right after the word before it, or right before the next one
            let mut at = vec![back];
            if ["(", "["].contains(&sign) && p != back {
                at.push(p);
            }
            for at in at {
                let join = if ["=", "+"].contains(&sign) { format!(" {}", sign) } else { sign.to_string() };
                let rest = &code[at..];
                let rest = if sign == "(" && at == back { rest.trim_start() } else { rest };
                let space = if ["=", "+", ","].contains(&sign) && !rest.is_empty() && !rest.starts_with(' ') { " " } else { "" };
                set(format!("{}{}{}{}", &code[..at], join, space, rest), cost, false);
            }
            if end && sign == ")" && quotes == 1 && round > 0 {
                set(format!("{}\")", code), 3.0, false);
            }
        }
    }
    // the wrong kind of value: number("5") or text(5), around one piece
    if d.msg.contains("text") && d.msg.contains("number") || d.msg.contains("can't") {
        for x in b.iter().filter(|x| x.k == K::Word && w.made.contains(&code[x.s..x.e].to_lowercase()) || matches!(x.k, K::Text | K::Num)) {
            for f in ["number", "text"] {
                set(format!("{}{}({}){}", &code[..x.s], f, &code[x.s..x.e], &code[x.e..]), 4.6, true);
            }
        }
    }
    // it wants one more, or one less
    if d.msg.contains(" needs ") && d.msg.contains(" but got ") {
        if let Some(p) = code.rfind(')') {
            for v in ["0", "\"\""] {
                set(format!("{}, {}{}", &code[..p], v, &code[p..]), 6.5, true);
            }
        }
    }
    // a word that's one too many
    for (i, x) in b.iter().enumerate().filter(|x| x.1.k != K::Sign) {
        let twice = i > 0 && low(i) == low(i - 1);
        if !twice && low(i) != hl || x.k == K::Text && !twice {
            continue;
        }
        set(format!("{}{}", &code[..x.s], code[x.e..].trim_start()), if twice { 2.2 } else if low(i) == hl { 5.5 } else { 7.5 }, !twice);
    }
    out.extend(out2);
}

// ---- trying them ----
fn after(rows: &[Row], t: &Try, why: &str) -> Vec<Row> {
    let mut r: Vec<Row> = rows.to_vec();
    for e in &t.edits {
        match e {
            Edit::Set(k, s) => {
                r[*k].text = s.clone();
                r[*k].note(why, t.guess);
            }
            Edit::Put(k, s) => {
                let mut n = Row::new(None, s.clone());
                n.note(why, t.guess);
                r.insert(*k, n);
            }
            Edit::Cut(k) => {
                r[*k].cut = true;
                r[*k].text.clear();
                r[*k].note(why, t.guess);
            }
            Edit::Move(a, b) => {
                let mut x = r.remove(*a);
                x.note(why, t.guess);
                r.insert(*b, x);
            }
        }
    }
    r
}
pub fn whole(rows: &[Row]) -> String {
    rows.iter().map(|r| r.text.as_str()).collect::<Vec<_>>().join("\n")
}
// where the first mistake is, in this file. None: there's none. Some(None): it's in another file
fn first_wrong(path: &Path, src: &str) -> Option<Option<(usize, String)>> {
    match fix::joined(path, src) {
        Err(d) => Some(Some((d.line, d.msg))),
        Ok((j, k)) => compile(&j.src).err().map(|d| j.from.get(d.line.wrapping_sub(1)).filter(|f| f.0 == k).map(|f| (f.1, d.msg.clone()))),
    }
}

fn a_line(rows: &[Row], n: usize) -> bool {
    rows.get(n.wrapping_sub(1)).map_or(false, |r| !r.cut)
}
// the mistake that's being put right, and the program it's in
struct Spot<'a> {
    path: &'a Path,
    rows: &'a [Row],
    line: usize,
    d: &'a Diag,
    first: &'a Option<(usize, String)>, // where the program stops first
    was: &'a HashSet<(String, String)>, // the mistakes it has: the line and the words
    had: usize,
    lost: &'a HashSet<String>, // names the program uses and never makes: their mistakes were there before
}
// tries them all, a few at the same time, the likeliest first, until the ones that are left can't be better
fn try_all(list: &[Try], at: &Spot, until: Instant) -> Vec<Good> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let good = std::sync::Mutex::new(Vec::<Good>::new());
    let main = fix::main_file();
    let many = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 8);
    let go = || {
        fix::set_main(main.clone());
        loop {
            let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let Some(t) = list.get(n) else { break };
            if Instant::now() > until || good.lock().unwrap().iter().any(|g| g.0 + 0.9 < t.cost) {
                break;
            }
            if let Some(mut g) = try_one(t, at) {
                g.0 += n as f64 * 1e-6; // the same choice every time, whichever finished first
                good.lock().unwrap().push(g);
            }
        }
    };
    std::thread::scope(|s| {
        for _ in 0..many {
            let _ = std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, go);
        }
    });
    good.into_inner().unwrap()
}
fn try_one(t: &Try, at: &Spot) -> Option<Good> {
    let (rows, line, d, k) = (at.rows, at.line, at.d, at.line - 1);
    let r = after(rows, t, &d.msg);
    let src = whole(&r);
    // a quick look first: is the mistake gone from this line?
    let stops = at.first.as_ref().map(|f| f.0) == Some(line);
    let mut clean = false;
    if stops {
        let moved = t.edits.iter().map(|e| match e { Edit::Put(p, _) if *p <= k => 1, Edit::Move(..) => 1, _ => 0 }).sum::<usize>();
        match first_wrong(at.path, &src) {
            None => clean = !proof_on(),
            Some(Some(f)) if f.0 == line + moved && at.first.as_ref().map_or(true, |x| x.1 == f.1 || t.cost > 3.0) && a_line(&r, line + moved) && !matches!(t.edits[0], Edit::Cut(_)) => return None,
            _ => {}
        }
    }
    let (m, a) = if clean { (Vec::new(), Vec::new()) } else { fix::mistakes(at.path, &src) };
    let new = m.iter().filter(|(l, d)| !at.was.contains(&(r.get(l.wrapping_sub(1)).map_or(String::new(), |r| r.text.trim().to_string()), d.msg.clone()))).count();
    let touched = |l: usize| t.edits.iter().any(|e| match e { Edit::Set(p, _) => l == p + 1, Edit::Put(p, _) => l == p + 1, Edit::Move(_, p) => l == p + 1, Edit::Cut(_) => false });
    let here = r.iter().position(|x| x.from.is_some() && x.from == rows[k].from).map(|p| p + 1);
    let old = |x: &Diag| x.msg.contains("never given a value") && x.hl.as_ref().map_or(false, |h| at.lost.contains(&h.to_lowercase()));
    let gone = a.is_empty() || m.len() < at.had && new == 0
        // when it had to stop at this mistake, the ones after it only show up now
        || d.stop && m.iter().all(|(l, _)| *l > line)
        // it's right here now, and lets a mistake show that it was hiding
        || new < if stops { 12 } else { 3 } && !m.iter().any(|(l, x)| (touched(*l) || Some(*l) == here) && t.cost > 2.6 && !old(x) || x.msg == d.msg);
    if !gone {
        return None;
    }
    let more = m.iter().any(|(l, x)| (touched(*l) || Some(*l) == here) && !old(x)) as u8 as f64 * 2.4;
    Some((t.cost + more + new as f64 * if stops { 0.1 } else { 0.8 } + (if stops { 0.25 } else { 0.6 } * a.len() as f64).min(2.4), t.clone(), r, m, a))
}
// a program typed in a hurry, with misspelled words on many lines: every word that's close to a known one at once
fn spelled(rows: &[Row], always: bool) -> Option<Vec<Row>> {
    let w = all_words(rows);
    let code_of = |r: &Row| split_comment(&r.text).0.to_string();
    // every word outside text:  row, from, to, is it first, called, after a dot
    let words = |r: &Row| -> Vec<(usize, usize, bool, bool, bool)> {
        let code = code_of(r);
        let b = bits(&code);
        let at = |i: usize| b.get(i).map_or("", |x| &code[x.s..x.e]);
        let mut out = Vec::new();
        let from = unsure(&code, &b);
        for (i, x) in b.iter().enumerate() {
            if x.k == K::Word && !sure(&b, i, from, &code) || x.k == K::Text && from.is_some() {
                continue;
            }
            if x.k == K::Word {
                out.push((x.s, x.e, i == 0 && !["=", "+=", "-="].contains(&at(1)), at(i + 1) == "(", i > 0 && at(i - 1) == "."));
            } else if x.k == K::Text && code[x.s..].starts_with('"') {
                for (p, _) in code[x.s..x.e].match_indices('{') {
                    let from = x.s + p + 1;
                    let inner = code[from..x.e].split('}').next().unwrap_or("");
                    out.extend(bits(inner).iter().filter(|y| y.k == K::Word).map(|y| (from + y.s, from + y.e, false, false, false)));
                }
            }
        }
        out
    };
    let lost: HashSet<String> = w.own.keys().filter(|n| n.len() > 1 && !w.known(n)).cloned().collect();
    if lost.len() < 2 || !always && (lost.len() < 4 || lost.len() * 2 < w.own.len()) {
        return None;
    }
    // names that are nearly the same, when one of them never gets a value:  socre  scroe  score
    let mut to: HashMap<String, String> = HashMap::new();
    let mut names: Vec<&String> = w.own.keys().filter(|n| n.len() > 3 && (lost.contains(*n) || w.made.contains(*n) && !w.calls.contains(*n) && !key_words().any(|k| k == n.as_str()))).collect();
    names.sort();
    let close = |a: &str, b: &str| {
        let d = lev(a, b);
        d == 1 && !(a.len() == b.len() && a[..a.len() - 1] == b[..b.len() - 1]) || d == 2 && a.len() > 4 && b.len() > 4 && a.chars().next() == b.chars().next()
    };
    for u in names.iter().filter(|n| lost.contains(**n)) {
        // a word of Lakerek itself is closer:  pritn
        let mix = |s: &str| { let mut v: Vec<char> = s.chars().collect(); v.sort(); v };
        if !w.made.iter().any(|m| mix(m) == mix(u)) && w.near(u, true, true, false).first().map_or(false, |x| x.1 < 1.0 && !w.made.contains(&x.0) && !lost.contains(&x.0)) {
            continue;
        }
        let near: Vec<&&String> = names.iter().filter(|m| *m != u && close(m, u)).collect();
        if !near.iter().any(|m| w.made.contains(**m)) {
            continue;
        }
        let all: Vec<&String> = near.iter().map(|m| **m).chain([*u]).collect();
        let best = all.iter().max_by_key(|n| (plain_word(n), w.own[**n], w.made.contains(**n), std::cmp::Reverse(n.to_string()))).unwrap();
        for n in all.iter().filter(|n| **n != *best && (lost.contains(**n) || w.own[**n] <= 2 && !plain_word(n))) {
            to.insert(n.to_string(), best.to_string());
        }
    }
    let mut out = rows.to_vec();
    let mut changed = 0;
    for r in out.iter_mut() {
        if first_word(&r.text) == "import" {
            continue;
        }
        let mut text = r.text.clone();
        for (s, e, first, called, dotted) in words(r).into_iter().rev() {
            let was = r.text[s..e].to_lowercase();
            let now = if let Some(n) = to.get(&was) { n.clone() } else if lost.contains(&was) && !dotted {
                let v = w.near(&was, first, called, false);
                match &v[..] {
                    [a, rest @ ..] if a.1 < 1.9 && rest.first().map_or(true, |b| b.1 - a.1 > 0.12) => a.0.clone(),
                    _ => continue,
                }
            } else { continue };
            if now != was {
                text.replace_range(s..e, &now);
                changed += 1;
            }
        }
        if text != r.text {
            r.text = text;
            r.note("A misspelled word.", false);
        }
    }
    (changed > 1).then_some(out)
}
// slips that show themselves, wherever the first mistake is:   a, , b    end paeg    thing pet hasname    size or big
fn slips(rows: &mut [Row]) {
    let w = all_words(rows);
    const ENDS: &[&str] = &["page", "if", "loop", "function", "row", "test", "try", "form", "card", "popup", "tab", "live", "interface", "thing"];
    for r in rows.iter_mut() {
        let code = split_comment(&r.text).0.to_string();
        let b = bits(&code);
        let at = |i: usize| b.get(i).map_or("", |x| &code[x.s..x.e]);
        let mut text = r.text.clone();
        let first = at(0).to_lowercase();
        for i in (1..b.len()).rev() {
            if at(i) == "," && at(i - 1) == "," {
                text.replace_range(b[i - 1].e..b[i].e, "");
            }
        }
        if first == "end" && b.len() == 2 && b[1].k == K::Word && !w.known(&at(1).to_lowercase()) && !w.made.contains(&at(1).to_lowercase()) {
            let was = at(1).to_lowercase();
            let mix = |s: &str| { let mut v: Vec<char> = s.chars().collect(); v.sort(); v };
            let fits: Vec<&&str> = ENDS.iter().filter(|e| mix(e) == mix(&was) || e.len() > 2 && lev(e, &was) == 1).collect();
            if let [one] = fits[..] {
                text.replace_range(b[1].s..b[1].e, one);
            }
        }
        if first == "thing" && b.len() > 2 && !(0..b.len()).any(|i| at(i) == "has") && at(2).starts_with("has") && at(2).len() > 4 {
            text.insert(b[2].s + 3, ' ');
        }
        if (first == "function" || first == "thing") && text == r.text {
            let eq = (0..b.len()).find(|i| at(*i) == "=").unwrap_or(b.len());
            for i in (2..eq).rev() {
                let v = at(i).to_lowercase();
                if at(i - 1) == "or" && b[i].k == K::Word && (i + 1 == eq || at(i + 1) == ",") && !w.calls.contains(&v) && w.own.get(&v).map_or(true, |n| *n < 2) && !["nothing", "yes", "no", "true", "false", "pi", "number", "text"].contains(&v.as_str()) {
                    text.replace_range(b[i].s..b[i].e, &format!("\"{}\"", at(i)));
                }
            }
        }
        if text != r.text {
            r.text = text;
            r.note("A slip of the keys.", false);
        }
    }
}
// goes on until there are no mistakes left, or none that it can put right
pub fn mend(path: &Path, mut rows: Vec<Row>, ask: &mut dyn FnMut(&Ask) -> Option<usize>) -> (Vec<Row>, Vec<Diag>, Vec<Ask>) {
    slips(&mut rows);
    let first = mend_from(path, rows.clone(), ask, false);
    if first.1.len() < 2 || !first.2.is_empty() {
        return meant(path, lone_names(path, first));
    }
    // some are left: maybe it goes better with the misspelled words put right first
    let again = mend_from(path, rows, ask, true);
    meant(path, lone_names(path, if again.1.len() < first.1.len() { again } else { first }))
}
// a program that had mistakes, and now runs, but with lines that can't do what they say
fn meant(path: &Path, (mut rows, left, asked): (Vec<Row>, Vec<Diag>, Vec<Ask>)) -> (Vec<Row>, Vec<Diag>, Vec<Ask>) {
    if !left.is_empty() || !asked.is_empty() {
        return (rows, left, asked);
    }
    let mut no: HashSet<String> = HashSet::new();
    for _ in 0..60 {
        if !fix::mistakes(path, &whole(&rows)).1.is_empty() {
            break;
        }
        // the line numbers there don't count the rows that were taken out
        let live: Vec<usize> = (0..rows.len()).filter(|i| !rows[*i].cut).collect();
        let notes = fix::NOTES.with(|n| n.borrow().clone());
        let Some((new, key)) = notes.iter().find_map(|d| {
            let k = *live.get(d.line.wrapping_sub(1))?;
            let key = format!("{}{}", k, d.msg);
            if no.contains(&key) {
                return None;
            }
            let new = if d.msg.starts_with("This check can never be yes, because it's inside") { else_ifs(&rows, k) } else if d.msg.starts_with("This prints true or false") { set_and_show(&rows, k, &d.fix) } else { None };
            Some((new, key))
        }) else { break };
        no.insert(key);
        if let Some(new) = new {
            if fix::mistakes(path, &whole(&new)).1.is_empty() {
                rows = new;
            }
        }
    }
    (rows, left, asked)
}
// the row that ends the block row k opens, when nothing like an `else` is in between
fn end_of(rows: &[Row], k: usize) -> Option<usize> {
    let mut d = 0;
    for (i, r) in rows.iter().enumerate().skip(k + 1).filter(|r| !r.1.cut) {
        let w = first_word(&r.text);
        if w == "end" && first_word(&r.text.trim_start()[3..]) != "=" {
            if d == 0 {
                return Some(i);
            }
            d -= 1;
        } else if d == 0 && (w == "else" || r.text.trim().eq_ignore_ascii_case("if it fails")) {
            return None;
        } else if opens(&r.text).is_some() {
            d += 1;
        }
    }
    None
}
// if a / if b / end if / end if   turns into   if a / else if b / end if
fn else_ifs(rows: &[Row], k: usize) -> Option<Vec<Row>> {
    if first_word(&rows[k].text) != "if" {
        return None;
    }
    let up = (0..k).rev().find(|i| !rows[*i].cut && matches!(first_word(&rows[*i].text).as_str(), "if" | "else") && deep(&rows[*i].text) < deep(&rows[k].text))?;
    let (mine, theirs) = (end_of(rows, k)?, end_of(rows, up)?);
    if (mine + 1..theirs).any(|i| !rows[i].cut && !split_comment(&rows[i].text).0.trim().is_empty()) {
        return None;
    }
    let why = "Two checks that can't both be true were one inside the other.";
    let (to, was) = (gap(&rows[up].text).to_string(), gap(&rows[k].text).to_string());
    let mut out = rows.to_vec();
    for i in k..mine {
        if let Some(x) = out[i].text.strip_prefix(&was) {
            out[i].text = format!("{}{}{}", to, if i == k { "else " } else { "" }, x);
        }
    }
    out[k].note(why, true);
    if out[mine].from.is_none() {
        out.remove(mine);
    } else {
        out[mine].cut = true;
        out[mine].text.clear();
        out[mine].note(why, true);
    }
    Some(out)
}
// print(bill = "250")   turns into   bill = 250   and   print(bill)
fn set_and_show(rows: &[Row], k: usize, how: &str) -> Option<Vec<Row>> {
    let (one, two) = how.split_once("two lines:  ")?.1.split_once("   and   ")?;
    if top_comma(&rows[k].text) || first_word(&rows[k].text) != "print" {
        return None;
    }
    let why = "`=` inside print( ) is a check, so it printed true or false.";
    let mut out = rows.to_vec();
    let to = gap(&rows[k].text).to_string();
    out[k].text = format!("{}{}", to, one);
    out[k].note(why, true);
    let mut n = Row::new(None, format!("{}{}", to, two));
    n.note(why, true);
    out.insert(k + 1, n);
    Some(out)
}
// scoer = 0   isn't a mistake, but in a program that had some, and uses `score` everywhere else, it's one more typo
fn lone_names(path: &Path, (mut rows, mut left, asked): (Vec<Row>, Vec<Diag>, Vec<Ask>)) -> (Vec<Row>, Vec<Diag>, Vec<Ask>) {
    for (line, was, now) in worth_a_look(&whole(&rows)) {
        let k = line - 1;
        if k >= rows.len() || now == format!("{}s", was) || was == format!("{}s", now) {
            continue; // one and many are two names
        }
        let code = split_comment(&rows[k].text).0.to_string();
        let Some(x) = bits(&code).into_iter().find(|x| x.k == K::Word && code[x.s..x.e].to_lowercase() == was) else { continue };
        let mut new = rows.clone();
        new[k].text.replace_range(x.s..x.e, &now);
        let (_, a) = fix::mistakes(path, &whole(&new));
        if a.len() <= left.len() {
            new[k].note(&format!("Nothing else uses `{}`, and your program has a `{}`.", was, now), false);
            (rows, left) = (new, a);
        }
    }
    (rows, left, asked)
}
fn mend_from(path: &Path, mut rows: Vec<Row>, ask: &mut dyn FnMut(&Ask) -> Option<usize>, always: bool) -> (Vec<Row>, Vec<Diag>, Vec<Ask>) {
    let began = Instant::now();
    let old_text: HashMap<usize, String> = rows.iter().filter_map(|r| Some((r.from?, r.text.clone()))).collect();
    let long = Duration::from_secs(std::env::var("LAKEREK_FIX_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(12));
    let mut leave: HashSet<(String, String)> = HashSet::new(); // mistakes it couldn't put right
    let (mut never, mut again) = (HashSet::new(), 0);
    let mut asked: Vec<Ask> = Vec::new();
    let mut been: HashSet<String> = HashSet::new(); // never back to a version it already had
    let (mut mine, mut all) = fix::mistakes(path, &whole(&rows));
    for _ in 0..3 {
        let Some(r) = spelled(&rows, always) else { break };
        let (m, a) = fix::mistakes(path, &whole(&r));
        if std::env::var("LAKEREK_FIX_LOG").is_ok() {
            eprintln!("spelling: {} mistakes, then {}\n{}", all.len(), a.len(), whole(&r));
        }
        // one that stops everything hides the ones after it, so fewer unknown words is better too
        let odd = |r: &[Row]| { let w = all_words(r); w.own.keys().filter(|n| n.len() > 1 && !w.known(n)).count() };
        if a.len() >= all.len() && odd(&r) * 2 > odd(&rows) {
            break;
        }
        (rows, mine, all) = (r, m, a);
    }
    for _ in 0..60 {
        let todo: Vec<(usize, Diag)> = mine.iter().filter(|(l, d)| rows.get(l.wrapping_sub(1)).map_or(false, |r| !leave.contains(&(r.text.clone(), d.msg.clone())))).cloned().collect();
        // the one that stops the program first is the likeliest to be behind the others
        let mut todo = todo;
        let first = first_wrong(path, &whole(&rows)).flatten();
        let stops = first.as_ref().map(|f| f.0);
        if let Some(p) = stops.and_then(|s| todo.iter().position(|t| t.0 == s)) {
            let t = todo.remove(p);
            todo.insert(0, t);
        }
        todo.truncate(4);
        if todo.is_empty() || began.elapsed() > long {
            break;
        }
        // one mistake can cause another further up, so a few are looked at before choosing which to put right
        let w = all_words(&rows);
        been.insert(whole(&rows));
        let lost: HashSet<String> = w.own.keys().filter(|n| n.len() > 2 && !w.well.contains(*n) && !w.calls.contains(*n) && !key_words().any(|k| k == n.as_str())).cloned().collect();
        let mut top: Option<(f64, usize, Diag, Vec<Good>)> = None;
        for (line, d) in todo {
            let k = line - 1;
            // a good answer that leaves fewer mistakes: no need to look further
            if top.as_ref().map_or(false, |t| t.0 < 3.6 || t.3[0].1.cost < 3.5 && t.3[0].4.len() < all.len()) {
                break;
            }
            let from = Instant::now();
        let mut list = tries(&rows, k, &d, &w);
        // pet("Rex")  needs one more input: another name instead of `pet`, or none, doesn't put that right
        if d.msg.contains(" inputs but got ") || d.msg.contains(" input but got ") {
            let name = d.hl.clone().unwrap_or_default().to_lowercase();
            list.retain(|t| matches!(&t.edits[..], [Edit::Set(j, s)] if *j == k && bits(split_comment(s).0).iter().filter(|x| s[x.s..x.e].eq_ignore_ascii_case(&name)).count() >= bits(split_comment(&rows[k].text).0).iter().filter(|x| rows[k].text[x.s..x.e].eq_ignore_ascii_case(&name)).count()));
        }
        list.sort_by(|a, b| a.cost.total_cmp(&b.cost));
        let mut tried: HashSet<String> = been.clone();
        list.retain(|t| tried.insert(whole(&after(&rows, t, ""))));
        list.truncate(700);
        let was: HashSet<(String, String)> = mine.iter().map(|(l, d)| (rows[l.saturating_sub(1).min(rows.len() - 1)].text.trim().to_string(), d.msg.clone())).collect();
        let at = Spot { path, rows: &rows, line, d: &d, first: &first, was: &was, had: mine.len(), lost: &lost };
        let mut good = try_all(&list, &at, from + Duration::from_millis(2500).min(long.saturating_sub(began.elapsed())));
        good.sort_by(|a, b| a.0.total_cmp(&b.0));
        if std::env::var("LAKEREK_FIX_LOG").is_ok() {
            eprintln!("line {} {} [{}] {} ways", line, d.msg, d.hl.clone().unwrap_or_default(), list.len());
            list.iter().take(12).for_each(|t| eprintln!("   try {:.2} {}", t.cost, show_way(t)));
            good.iter().take(5).for_each(|g| eprintln!("   ok  {:.2} {}", g.0, show_way(&g.1)));
        }
            match good.first() {
                None => { leave.insert((rows[k].text.clone(), d.msg.clone())); }
                Some(g) => if top.as_ref().map_or(true, |t| g.0 < t.0) {
                    top = Some((g.0, line, d, good));
                }
            }
        }
        let Some((_, line, d, mut good)) = top else { continue };
        let k = line - 1;
        let best = &good[0];
        // two ways that are just as likely, and don't do the same thing
        let made = |r: &[Row]| fix::joined(path, &whole(r)).ok().and_then(|(j, _)| compile_to(&j.src, true).ok()).map(|c| c.0.lines().filter(|l| !l.starts_with("const SRC")).collect::<String>());
        let first = made(&best.2);
        let mut ways = vec![0];
        for (i, g) in good.iter().enumerate().skip(1).take(8) {
            if g.0 - best.0 < 0.12 && ways.len() < 3 && !g.1.both && !best.1.both && (first.is_none() || made(&g.2) != first) && ways.iter().all(|w| show_way(&good[*w].1) != show_way(&g.1)) {
                let tight = |s: String| s.replace(' ', "");
                if tight(show_way(&good[0].1)) != tight(show_way(&g.1)) {
                    ways.push(i);
                }
            }
        }
        let mut pick = 0;
        if ways.len() > 1 {
            let q = Ask { line: rows[k].from.map_or(line, |f| f + 1), text: rows[k].text.trim().to_string(), msg: d.msg.clone(), ways: ways.iter().map(|w| show_way(&good[*w].1)).collect() };
            match ask(&q) {
                Some(p) if p < ways.len() => pick = ways[p],
                _ => {
                    never.insert((rows[k].text.clone(), d.msg.clone()));
                    leave.insert((rows[k].text.clone(), d.msg.clone()));
                    asked.push(q);
                    continue;
                }
            }
        }
        let (_, _, r, m, a) = good.swap_remove(pick);
        (rows, mine, all) = (r, m, a);
        // what was hidden before may have an answer now
        if again < 6 && !leave.is_empty() {
            again += 1;
            leave = never.clone();
        }
    }
    // a line that changed and still has a mistake goes back to how it was
    let bad: Vec<usize> = mine.iter().map(|(l, _)| l - 1).filter(|j| rows.get(*j).map_or(false, |r| !r.cut && r.from.and_then(|f| old_text.get(&f)).map_or(false, |o| *o != r.text))).collect();
    for j in bad {
        let mut r = rows.clone();
        r[j] = Row::new(rows[j].from, old_text[&rows[j].from.unwrap()].clone());
        let (m, a) = fix::mistakes(path, &whole(&r));
        // if x,, print("yes")    one mistake for another isn't any better
        let odd = |d: &Diag| d.msg.starts_with("I didn't expect") || d.msg.starts_with("Something is missing");
        let worse = mine.iter().any(|(l, d)| *l == j + 1 && odd(d)) && !m.iter().any(|(l, d)| *l == j + 1 && odd(d));
        if a.len() < all.len() || a.len() == all.len() && (worse || m.iter().any(|(l, d)| *l == j + 1 && d.msg.contains("never given a value"))) {
            (rows, all) = (r, a);
        }
    }
    (rows, all, asked)
}
// how good, what changed, the program after it, and the mistakes it still has
type Good = (f64, Try, Vec<Row>, Vec<(usize, Diag)>, Vec<Diag>);
fn show_way(t: &Try) -> String {
    t.edits.iter().map(|e| match e {
        Edit::Set(_, s) => split_comment(s).0.trim().to_string(),
        Edit::Put(k, s) => format!("{}   (a new line above line {})", s.trim(), k + 1),
        Edit::Cut(_) => "take the line out".to_string(),
        Edit::Move(a, b) => format!("move line {} above line {}", a + 1, b + 1),
    }).collect::<Vec<_>>().join(", ")
}

// does a program from another language count from 0?   names[0]   range(5)   names[len(names) - 1]
pub fn from_zero(src: &str) -> bool {
    src.lines().any(|l| {
        let code = split_comment(l).0;
        let l: String = bits(code).iter().filter(|x| x.k != K::Text).map(|x| code[x.s..x.e].to_lowercase()).collect();
        let one = l.split("range(").skip(1).any(|r| { let mut d = 0; !r.chars().take_while(|c| { d += (*c == '(') as i32 - (*c == ')') as i32; d >= 0 }).any(|c| c == ',') || r.starts_with("0,") || r.starts_with("1,len") && !r.contains("+1)") });
        one || l.contains("[0]") || l.contains("-1]") || l.contains("[:") || l.contains("[0:") || l.contains("+1]") || l.contains("=0;") || l.contains("enumerate(") || l.contains(".substring(") || l.contains(".slice(") || l.contains(".charat(")
    })
}
// not a mistake, but hardly meant:  odne = done + 1   makes a name that nothing uses, next to one that's nearly the same
pub fn worth_a_look(src: &str) -> Vec<(usize, String, String)> {
    let rows: Vec<Row> = src.lines().enumerate().map(|(i, l)| Row::new(Some(i), l.to_string())).collect();
    let w = all_words(&rows);
    let mut out = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        let code = split_comment(&r.text).0;
        let b = bits(code);
        // best = 5        if score > best, best = score        button "Add", n += 1
        let part = matches!(b.first().map(|x| code[x.s..x.e].to_lowercase()).as_deref(), Some("if" | "else" | "button" | "on" | "is" | "loop" | "every" | "otherwise"));
        let set = |i: usize| b[i].k == K::Word && b.get(i + 1).map_or(false, |x| ["=", "+=", "-="].contains(&&code[x.s..x.e]));
        let Some(x) = (0..b.len()).find(|i| set(*i) && (*i == 0 || part && &code[b[*i - 1].s..b[*i - 1].e] == "," && round_open(&code[..b[*i].s]) == 0)).map(|i| &b[i]) else { continue };
        let n = code[x.s..x.e].to_lowercase();
        if n.len() < 3 || w.own.get(&n) != Some(&1) || w.calls.contains(&n) {
            continue;
        }
        let near = w.own.iter().filter(|(o, k)| **k > 1 && w.made.contains(*o) && o.len() > 2 && lev(o, &n) <= 1 + (n.len() > 7) as usize
            // dotx and doty, page1 and page2 are two names, not one with a typo
            && !(o.len() == n.len() && lev(o, &n) == 1 && o[..o.len() - 1] == n[..n.len() - 1]) && !n.ends_with(|c: char| c.is_ascii_digit()))
            .min_by_key(|(o, k)| (lev(o, &n), usize::MAX - **k, o.to_string()));
        if let Some((o, _)) = near {
            out.push((i + 1, n, o.clone()));
        }
    }
    out
}
