// How a page looks, in simple English:   look ".card"  …  end look
// It becomes CSS, which is the only thing a browser understands. `lakerek convert style.css` goes the other way.
use crate::{dg, Diag};

const KNOWN: &str = " accent-color align-content align-items align-self all animation animation-composition animation-delay animation-direction animation-duration animation-fill-mode animation-iteration-count animation-name animation-play-state animation-range animation-timeline animation-timing-function appearance aspect-ratio backdrop-filter backface-visibility background background-attachment background-blend-mode background-clip background-color background-image background-origin background-position background-position-x background-position-y background-repeat background-size block-size border border-block border-block-color border-block-end border-block-start border-block-style border-block-width border-bottom border-bottom-color border-bottom-left-radius border-bottom-right-radius border-bottom-style border-bottom-width border-collapse border-color border-image border-image-outset border-image-repeat border-image-slice border-image-source border-image-width border-inline border-inline-color border-inline-end border-inline-start border-inline-style border-inline-width border-left border-left-color border-left-style border-left-width border-radius border-right border-right-color border-right-style border-right-width border-spacing border-style border-top border-top-color border-top-left-radius border-top-right-radius border-top-style border-top-width border-width bottom box-decoration-break box-shadow box-sizing break-after break-before break-inside caption-side caret-color clear clip clip-path clip-rule color color-scheme column-count column-fill column-gap column-rule column-rule-color column-rule-style column-rule-width column-span column-width columns contain contain-intrinsic-height contain-intrinsic-size contain-intrinsic-width container container-name container-type content content-visibility counter-increment counter-reset counter-set cursor direction display empty-cells fill fill-opacity fill-rule filter flex flex-basis flex-direction flex-flow flex-grow flex-shrink flex-wrap float font font-display font-family font-feature-settings font-kerning font-optical-sizing font-size font-size-adjust font-stretch font-style font-synthesis font-variant font-variant-caps font-variant-east-asian font-variant-ligatures font-variant-numeric font-variation-settings font-weight ascent-override descent-override line-gap-override size-adjust src unicode-range forced-color-adjust gap grid grid-area grid-auto-columns grid-auto-flow grid-auto-rows grid-column grid-column-end grid-column-start grid-row grid-row-end grid-row-start grid-template grid-template-areas grid-template-columns grid-template-rows hanging-punctuation height hyphens image-orientation image-rendering inline-size inset inset-block inset-block-end inset-block-start inset-inline inset-inline-end inset-inline-start interpolate-size isolation justify-content justify-items justify-self left letter-spacing line-break line-clamp line-height list-style list-style-image list-style-position list-style-type margin margin-block margin-block-end margin-block-start margin-bottom margin-inline margin-inline-end margin-inline-start margin-left margin-right margin-top marker marker-end marker-mid marker-start mask mask-clip mask-composite mask-image mask-mode mask-origin mask-position mask-repeat mask-size mask-type max-block-size max-height max-inline-size max-width min-block-size min-height min-inline-size min-width mix-blend-mode navigation object-fit object-position offset offset-anchor offset-distance offset-path offset-position offset-rotate opacity order orphans osx-font-smoothing font-smoothing outline outline-color outline-offset outline-style outline-width overflow overflow-anchor overflow-clip-margin overflow-scrolling overflow-wrap overflow-x overflow-y overscroll-behavior overscroll-behavior-x overscroll-behavior-y padding padding-block padding-block-end padding-block-start padding-bottom padding-inline padding-inline-end padding-inline-start padding-left padding-right padding-top page page-break-after page-break-before page-break-inside paint-order perspective perspective-origin place-content place-items place-self pointer-events position print-color-adjust quotes resize right rotate row-gap scale scroll-behavior scroll-margin scroll-margin-bottom scroll-margin-left scroll-margin-right scroll-margin-top scroll-padding scroll-padding-bottom scroll-padding-left scroll-padding-right scroll-padding-top scroll-snap-align scroll-snap-stop scroll-snap-type scroll-timeline scrollbar-color scrollbar-gutter scrollbar-width shape-image-threshold shape-margin shape-outside shape-rendering size speak stop-color stop-opacity stroke stroke-dasharray stroke-dashoffset stroke-linecap stroke-linejoin stroke-miterlimit stroke-opacity stroke-width syntax inherits initial-value tab-size table-layout tap-highlight-color text-align text-align-last text-anchor text-decoration text-decoration-color text-decoration-line text-decoration-skip-ink text-decoration-style text-decoration-thickness text-emphasis text-fill-color text-indent text-justify text-orientation text-overflow text-rendering text-shadow text-size-adjust text-stroke text-stroke-color text-stroke-width text-transform text-underline-offset text-underline-position text-wrap top touch-action touch-callout transform transform-box transform-origin transform-style transition transition-behavior transition-delay transition-duration transition-property transition-timing-function translate unicode-bidi user-drag user-select vector-effect vertical-align view-timeline view-transition-name visibility white-space widows width will-change word-break word-spacing word-wrap writing-mode box-orient z-index zoom ";
// easier names for the ones people use most
const EASY: &[(&str, &str)] = &[("text color", "color"), ("text size", "font-size"), ("text weight", "font-weight"), ("round", "border-radius"), ("layer", "z-index"), ("shadow", "box-shadow")];
// a plain number here is a number of dots on the screen:  padding 12  is  padding: 12px
const DOTS: &str = " width height min-width max-width min-height max-height top left right bottom inset gap row-gap column-gap font-size border border-top border-bottom border-left border-right border-width border-radius border-top-left-radius border-top-right-radius border-bottom-left-radius border-bottom-right-radius border-top-width border-bottom-width border-left-width border-right-width outline outline-width outline-offset letter-spacing word-spacing text-indent text-underline-offset flex-basis translate background-size background-position box-shadow text-shadow perspective border-spacing column-width scroll-margin-top scroll-margin-bottom ";
fn dots(p: &str) -> bool {
    DOTS.contains(&format!(" {} ", p)) || p.starts_with("padding") || p.starts_with("margin")
}
fn known(p: &str) -> bool {
    let plain = ["-webkit-", "-moz-", "-ms-"].iter().find_map(|v| p.strip_prefix(v)).unwrap_or(p);
    !plain.is_empty() && KNOWN.contains(&format!(" {} ", plain))
}

enum Part {
    Line(String, String),
    Look(String, Vec<Part>),
    When(String, Vec<Part>),
    Move(String, Vec<(String, Vec<Part>)>),
    Face(Vec<Part>),
}

// what's in front of a comment.  #fff  is a colour,  # words  is a comment
fn plain_line(l: &str) -> &str {
    let t = l.trim();
    if t.starts_with('#') {
        return "";
    }
    let b = t.as_bytes();
    let mut q = 0u8;
    for i in 0..b.len() {
        if q != 0 {
            if b[i] == q { q = 0 }
        } else if b[i] == b'"' || b[i] == b'\'' {
            q = b[i];
        } else if b[i] == b'#' && i > 0 && b[i - 1] == b' ' && b.get(i + 1).map_or(true, |c| *c == b' ') {
            return t[..i].trim_end();
        }
    }
    t
}
// the text in quotes at the start, and what comes after it
fn quoted(t: &str) -> Option<(&str, &str)> {
    let q = t.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let end = t[1..].find(q)? + 1;
    Some((&t[1..end], t[end + 1..].trim()))
}
// the pieces between spaces, without cutting inside ( ) or quotes
fn pieces(v: &str) -> Vec<String> {
    let (mut out, mut now, mut deep, mut q) = (vec![], String::new(), 0, '\0');
    for c in v.chars() {
        if q != '\0' {
            now.push(c);
            if c == q { q = '\0' }
            continue;
        }
        match c {
            '"' | '\'' => { q = c; now.push(c) }
            '(' | '{' => { deep += 1; now.push(c) }
            ')' | '}' => { deep -= 1; now.push(c) }
            ' ' if deep == 0 => if !now.is_empty() { out.push(std::mem::take(&mut now)) },
            ',' if deep == 0 => { if !now.is_empty() { out.push(std::mem::take(&mut now)) } out.push(",".into()) }
            _ => now.push(c),
        }
    }
    if !now.is_empty() { out.push(now) }
    out
}
fn glue(p: &[String]) -> String {
    p.iter().enumerate().map(|(i, x)| if i == 0 || x == "," { x.clone() } else { format!(" {}", x) }).collect()
}
fn bare(x: &str) -> bool {
    let n = x.strip_prefix('-').unwrap_or(x);
    n.chars().any(|c| ('1'..='9').contains(&c)) && n.chars().all(|c| c.is_ascii_digit() || c == '.') && n.matches('.').count() < 2
}
fn name_ok(n: &str) -> bool {
    !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_')
}
// {orange}  is the value called orange
fn fill(v: &str) -> String {
    let mut out = String::new();
    let mut rest = v;
    while let Some(a) = rest.find('{') {
        let (mut deep, mut z) = (0, None);
        for (i, c) in rest[a..].char_indices() {
            match c { '{' => deep += 1, '}' => { deep -= 1; if deep == 0 { z = Some(a + i); break } } _ => {} }
        }
        let Some(z) = z else { break };
        let inside = rest[a + 1..z].trim();
        let (n, other) = match inside.split_once(" or ") { Some((n, o)) => (n.trim(), Some(o.trim())), None => (inside, None) };
        out.push_str(&rest[..a]);
        if name_ok(n) {
            out.push_str(&match other { Some(o) => format!("var(--{}, {})", n, fill(o)), None => format!("var(--{})", n) });
        } else {
            out.push_str(&rest[a..=z]);
        }
        rest = &rest[z + 1..];
    }
    out + rest
}
fn value(p: &str, v: &str, raw: bool) -> String {
    let (v, must) = match v.strip_suffix(" important") { Some(x) => (x.trim(), " !important"), None => (v, "") };
    let mut bits = pieces(v);
    if !raw && dots(p) {
        for (i, b) in bits.iter_mut().enumerate() {
            // the numbers after  /  or in a  url  stay as they are
            if bare(b) && !(p.starts_with("border-image") && i > 0) { b.push_str("px") }
        }
    }
    fill(&glue(&bits)) + must
}
// border radius 12   →   ("border-radius", "12px")
fn line_of(t: &str) -> Result<(String, String), (String, String)> {
    if let Some((n, v)) = t.split_once(" = ") {
        if name_ok(n.trim()) {
            return Ok((format!("--{}", n.trim()), fill(v.trim())));
        }
    }
    if let Some((n, v)) = t.split_once(": ") {
        let n = n.trim().replace(' ', "-");
        if known(&n) {
            return Ok((n.clone(), value(&n, v.trim(), true)));
        }
    }
    let w: Vec<&str> = t.split(' ').filter(|x| !x.is_empty()).collect();
    for n in (1..=w.len().min(6)).rev() {
        let said = w[..n].join(" ").to_lowercase();
        let hit = EASY.iter().find(|e| e.0 == said).map(|e| e.1.to_string()).or_else(|| {
            let p = said.replace(' ', "-");
            [p.clone(), format!("-{}", p)].into_iter().find(|p| known(p) && (!p.starts_with('-') || p[1..].contains('-')))
        });
        let Some(p) = hit else { continue };
        // the rest of the line as it was written, with its own spaces
        let v = w[n..].join(" ");
        if v.is_empty() {
            return Err((format!("`{}` needs a value after it.", said), format!("like: {} {}", said, if dots(&p) { "12" } else if p.contains("color") { "orange" } else { "none" })));
        }
        return Ok((p.clone(), value(&p, &v, false)));
    }
    let first = w.first().copied().unwrap_or("");
    let all = KNOWN.split_whitespace().map(|k| k.replace('-', " ")).chain(EASY.iter().map(|e| e.0.to_string())).chain(LINES.iter().map(|l| l.trim_end_matches(" orange").to_string()));
    let near = all.filter_map(|k| {
        let n = k.split(' ').count();
        (w.len() >= n).then(|| (far(&w[..n].join(" ").to_lowercase(), &k), k))
    }).filter(|(d, k)| *d <= 1 + k.len() / 6).min_by_key(|(d, k)| (*d, usize::MAX - k.len()));
    Err((format!("I don't know `{}` as part of a look.", first), match near {
        Some((_, k)) => format!("did you mean  {}  ?", k),
        None => "write what to change and then its value, like:  background orange   or   padding 12 20".into(),
    }))
}
fn far(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut last = row[0];
        row[0] = i + 1;
        for j in 0..b.len() {
            let up = row[j + 1];
            row[j + 1] = (up + 1).min(row[j] + 1).min(last + (x != b[j]) as usize);
            last = up;
        }
    }
    row[b.len()]
}
// screen up to 600 and less motion   →   (max-width: 600px) and (prefers-reduced-motion: reduce)
fn when(t: &str) -> Option<String> {
    if let Some(x) = t.strip_prefix("able ") {
        return Some(format!("@supports {}", quoted(x).filter(|q| q.1.is_empty())?.0));
    }
    let size = |x: &str| -> Option<String> { let x = x.trim(); if bare(x) { Some(format!("{}px", x)) } else if x.chars().next()?.is_ascii_digit() && !x.contains(' ') { Some(x.into()) } else { None } };
    let mut out = vec![];
    let mut rest = t.trim();
    while !rest.is_empty() {
        let bit;
        if let Some((q, after)) = quoted(rest) {
            bit = q;
            rest = match after { "" => "", a => a.strip_prefix("and ")?.trim() };
            out.push(bit.to_string());
            continue;
        }
        (bit, rest) = match rest.split_once(" and ") { Some((a, b)) => (a.trim(), b.trim()), None => (rest, "") };
        out.push(match bit {
            "less motion" => "(prefers-reduced-motion: reduce)".into(),
            "any motion" => "(prefers-reduced-motion: no-preference)".into(),
            "touch" => "(pointer: coarse)".into(),
            "mouse" => "(hover: hover)".into(),
            "no mouse" => "(hover: none)".into(),
            "dark" => "(prefers-color-scheme: dark)".into(),
            "light" => "(prefers-color-scheme: light)".into(),
            "printing" => "print".into(),
            "wide" => "(orientation: landscape)".into(),
            "tall" => "(orientation: portrait)".into(),
            _ => {
                let (k, x) = if let Some(x) = bit.strip_prefix("screen height ") { ("height", x) } else { ("width", bit.strip_prefix("screen ")?) };
                if let Some(a) = x.strip_prefix("up to ") { format!("(max-{}: {})", k, size(a)?) }
                else if let Some(a) = x.strip_prefix("from ") { format!("(min-{}: {})", k, size(a)?) }
                else { let (a, b) = x.split_once(" to ")?; format!("(min-{}: {}) and (max-{}: {})", k, size(a)?, k, size(b)?) }
            }
        });
    }
    if out.is_empty() { None } else { Some(format!("@media {}", out.join(" and "))) }
}

// ---- ready-made lines: one line in simple English, for what takes a few in CSS ----
const LINES: &[&str] = &["glow orange", "lift", "grow", "shrink", "tilt", "glass", "soft shadow", "round corners", "side by side", "stacked", "centered", "in the middle", "appear", "zoom in", "blur in", "float", "pulse", "spin", "sway"];
// the movements they use
const MOVES: &[(&str, &str)] = &[
    ("lak-appear", "from{opacity:0;translate:0 28px}"), ("lak-from-left", "from{opacity:0;translate:-60px 0}"), ("lak-from-right", "from{opacity:0;translate:60px 0}"), ("lak-from-above", "from{opacity:0;translate:0 -40px}"),
    ("lak-zoom-in", "from{opacity:0;scale:.86}"), ("lak-blur-in", "from{opacity:0;filter:blur(14px)}"),
    ("lak-float", "50%{transform:translateY(-12px)}"), ("lak-pulse", "50%{transform:scale(1.045)}"), ("lak-spin", "to{transform:rotate(1turn)}"), ("lak-sway", "0%,100%{transform:rotate(-2.2deg)}50%{transform:rotate(2.2deg)}"),
];
fn ready_line(t: &str) -> Option<Vec<Part>> {
    let low = t.to_lowercase();
    let one = |p: &str, v: String| Part::Line(p.into(), v);
    let all = |l: &[(&str, &str)]| Some(l.iter().map(|x| Part::Line(x.0.into(), x.1.into())).collect::<Vec<_>>());
    let px = |x: &str| if bare(x) || x == "0" { Some(format!("{}px", x)) } else { None };
    if low == "glow" || low.starts_with("glow ") {
        let c = if t.len() > 5 { fill(t[5..].trim()) } else { "var(--go, currentColor)".into() };
        return Some(vec![one("box-shadow", format!("0 0 0 1px color-mix(in srgb, {} 55%, transparent), 0 14px 46px -8px color-mix(in srgb, {} 55%, transparent)", c, c))]);
    }
    if let Some(x) = low.strip_prefix("round corners") {
        let x = x.trim();
        return Some(vec![one("border-radius", if x.is_empty() { "16px".into() } else { px(x)? })]);
    }
    for (w, d) in [("side by side", "row"), ("stacked", "column")] {
        if let Some(x) = low.strip_prefix(w) {
            let gap = if x.trim().is_empty() { "16px".into() } else { px(x.trim())? };
            let mut p = vec![one("display", "flex".into()), one("flex-direction", d.into()), one("gap", gap)];
            if d == "row" { p.extend([one("flex-wrap", "wrap".into()), one("align-items", "center".into())]) }
            return Some(p);
        }
    }
    // 3 across     3 across 24     as many as fit, and never more than 3
    if let Some((n, x)) = low.split_once(" across") {
        let n: u32 = n.parse().ok().filter(|n| (1..=12).contains(n))?;
        let gap = if x.trim().is_empty() { "16px".into() } else { px(x.trim())? };
        return Some(vec![one("display", "grid".into()), one("gap", gap.clone()), one("grid-template-columns", format!("repeat(auto-fit, minmax(min(100%, max(200px, 100% / {} - {})), 1fr))", n, gap))]);
    }
    match low.as_str() {
        "lift" => return all(&[("translate", "0 -6px")]),
        "grow" => return all(&[("scale", "1.045")]),
        "shrink" => return all(&[("scale", ".96")]),
        "tilt" => return all(&[("rotate", "-1.6deg")]),
        "glass" => return all(&[("background", "color-mix(in srgb, currentColor 7%, transparent)"), ("-webkit-backdrop-filter", "blur(18px) saturate(1.3)"), ("backdrop-filter", "blur(18px) saturate(1.3)"), ("border", "1px solid color-mix(in srgb, currentColor 14%, transparent)")]),
        "soft shadow" => return all(&[("box-shadow", "0 2px 6px #0000001a, 0 18px 40px -14px #00000052")]),
        "centered" => return all(&[("display", "grid"), ("place-items", "center"), ("text-align", "center")]),
        "in the middle" => return all(&[("margin-left", "auto"), ("margin-right", "auto")]),
        _ => {}
    }
    // appear     appear from left     appear when seen     float for 3 seconds
    let (low, seen) = match low.strip_suffix(" when seen") { Some(x) => (x.to_string(), true), None => (low, false) };
    let (what, secs) = match low.split_once(" for ") {
        Some((a, b)) => (a.to_string(), Some(b.strip_suffix(" seconds").or_else(|| b.strip_suffix(" second"))?.trim().parse::<f64>().ok().filter(|n| *n > 0.0)?)),
        None => (low.clone(), None),
    };
    let (name, time, ever) = match what.as_str() {
        "appear" | "appear from below" => ("lak-appear", 0.75, false), "appear from left" => ("lak-from-left", 0.8, false), "appear from right" => ("lak-from-right", 0.8, false), "appear from above" => ("lak-from-above", 0.8, false),
        "zoom in" => ("lak-zoom-in", 0.7, false), "blur in" => ("lak-blur-in", 0.9, false),
        "float" => ("lak-float", 5.0, true), "pulse" => ("lak-pulse", 2.2, true), "spin" => ("lak-spin", 9.0, true), "sway" => ("lak-sway", 4.0, true),
        _ => return None,
    };
    if seen && ever { return None }
    let line = one("animation", format!("{} {}s {}", name, secs.unwrap_or(time), if ever && name == "lak-spin" { "linear infinite" } else if ever { "ease-in-out infinite" } else { "cubic-bezier(.22,1,.36,1) backwards" }));
    let mut moves = vec![line];
    // browsers that can't do this play it when the page opens
    if seen { moves.push(Part::When("@supports (animation-timeline: view())".into(), vec![one("animation", format!("{} linear both", name)), one("animation-timeline", "view()".into()), one("animation-range", "entry 0% entry 70%".into())])) }
    Some(vec![Part::When("@media (prefers-reduced-motion: no-preference)".into(), moves)])
}
// one line of a look.  lift when hovered   background orange when pressed
fn easy_line(t: &str) -> Result<Vec<Part>, (String, String)> {
    for (w, s) in [(" when hovered", "&:hover"), (" when pressed", "&:active"), (" when chosen", "&:focus-visible")] {
        let Some(x) = t.strip_suffix(w) else { continue };
        let inside = easy_line(x.trim())?;
        // it goes there softly, and back
        let soft = Part::Line("transition".into(), ["translate", "scale", "rotate", "box-shadow", "background-color", "border-color", "color", "opacity"].map(|p| format!("{} .28s cubic-bezier(.22,1,.36,1)", p)).join(","));
        return Ok(vec![soft, Part::Look(s.into(), inside)]);
    }
    match ready_line(t) { Some(p) => Ok(p), None => line_of(t).map(|(p, v)| vec![Part::Line(p, v)]) }
}
fn add(out: &mut Vec<Part>, new: Vec<Part>) {
    let hover = matches!(new.get(1), Some(Part::Look(s, _)) if s.starts_with("&:"));
    for (i, p) in new.into_iter().enumerate() {
        // the soft change goes first, once, so a  transition  of your own wins
        if hover && i == 0 { if !out.iter().any(|x| matches!(x, Part::Line(n, _) if n == "transition")) { out.insert(0, p) } } else { out.push(p) }
    }
}
// look card      the parts of a page by their own names, without quotes.   Gives the selector, and what's after the name
const PARTS: &[&str] = &["page", "title", "text", "button", "link", "picture", "card", "row", "column", "grid", "hero", "section", "heading", "menu", "footer", "input", "textbox", "table", "popup", "fold", "chart", "progress", "tabs", "badge"];
fn who(rest: &str) -> Option<(String, &str)> {
    if let Some((a, b)) = quoted(rest) { return Some((a.to_string(), b)) }
    let n = rest.chars().take_while(|c| c.is_ascii_alphabetic()).count();
    let (w, after) = rest.split_at(n);
    if !PARTS.contains(&w) || !(after.is_empty() || after.starts_with(',')) { return None }
    Some((match w { "page" => "body.lak-page".into(), "heading" => "#page#page .ui-section>h2".into(), "badge" => "#page#page .is-badge".into(), "button" => "#page#page .ui-button, #page#page a.is-button".into(), w => format!("#page#page .ui-{}", w) }, after))
}
fn names_part(l: &str) -> bool { l.strip_prefix("look ").map_or(false, |r| !r.starts_with(['"', '\'']) && who(plain_line(r).trim()).is_some()) }
// look ".card", round 12     all in one line
fn one_line(l: &str) -> bool { plain_line(l).strip_prefix("look ").and_then(|r| who(r.trim())).map_or(false, |q| q.1.starts_with(',')) }

// a mistake in one line, with the right words when they're known
fn wrong(ln: usize, t: &str, (msg, fix): (String, String)) -> Diag {
    let better = fix.strip_prefix("did you mean  ").and_then(|x| x.strip_suffix("  ?")).map(String::from);
    let mut d = dg(ln, msg, fix);
    if let Some(b) = better {
        let w: Vec<&str> = t.split(' ').filter(|x| !x.is_empty()).collect();
        d.hl = Some(w[..b.split(' ').count().min(w.len())].join(" "));
        d.swap = Some(b);
    }
    d
}
// lakerek fix: the words that are almost right. Gives the text, and for each line that changed: its number, what it was and what it is
pub fn mend(src: &str) -> (String, Vec<(usize, String, String, String)>) {
    let mut rows: Vec<String> = src.lines().map(String::from).collect();
    let mut done = vec![];
    for _ in 0..200 {
        let Err(d) = to_css(&rows.join("\n")) else { break };
        let (Some(hl), Some(better)) = (&d.hl, &d.swap) else { break };
        let Some(row) = rows.get_mut(d.line.wrapping_sub(1)) else { break };
        let was = row.clone();
        *row = row.replacen(hl.as_str(), better, 1);
        if *row == was { break }
        done.push((d.line, was, row.clone(), d.msg));
    }
    (rows.join("\n") + if src.ends_with('\n') { "\n" } else { "" }, done)
}
// at 0, 100, round 12   →   ("0, 100", Some("round 12"))
fn places_and_line(x: &str) -> (&str, Option<&str>) {
    let mut at = 0;
    for bit in x.split_inclusive(',') {
        if at > 0 && bit.trim().trim_end_matches(',').parse::<f64>().is_err() { return (x[..at].trim().trim_end_matches(','), Some(x[at..].trim())) }
        at += bit.len();
    }
    (x, None)
}
struct Reader<'a> { rows: Vec<&'a str>, at: usize }
impl Reader<'_> {
    fn block(&mut self, kind: &str, from: usize) -> Result<Vec<Part>, Diag> {
        let mut out = vec![];
        while self.at < self.rows.len() {
            let ln = self.at + 1;
            let t = plain_line(self.rows[self.at]);
            self.at += 1;
            if t.is_empty() { continue }
            let first = t.split(' ').next().unwrap();
            if first == "end" {
                let what = t[3..].trim();
                if what == kind && !kind.is_empty() { return Ok(out) }
                return Err(if kind.is_empty() { dg(ln, format!("There's nothing open for `{}` to end.", t), "take this line out.") } else { dg(ln, format!("`{}` doesn't fit here. The last thing that was opened is the `{}` on line {}.", t, kind, from), format!("write  end {}", kind)) });
            }
            let rest = t[first.len()..].trim();
            match first {
                "look" if rest.starts_with(['"', '\'']) || who(rest).is_some() => {
                    let Some((sel, after)) = who(rest) else { return Err(dg(ln, "The quote after `look` never ends.", "like: look \".card\"")) };
                    if sel.trim().is_empty() { return Err(dg(ln, "`look` needs to know which parts of the page it's for.", "like: look \".card\"   or   look \"h1\"")) }
                    let inside = if let Some(one) = after.strip_prefix(',') {
                        let mut all = vec![];
                        add(&mut all, easy_line(one.trim()).map_err(|e| wrong(ln, one.trim(), e))?);
                        all
                    } else if after.is_empty() {
                        self.block("look", ln)?
                    } else {
                        return Err(dg(ln, format!("I don't understand `{}` after the quotes.", after), "for one thing, put a comma in between:  look \".card\", round 12"));
                    };
                    out.push(Part::Look(sel.split_whitespace().collect::<Vec<_>>().join(" "), inside));
                }
                "when" => {
                    let Some(c) = when(rest) else { return Err(dg(ln, format!("I don't know when `{}` is.", rest), "use one of:  when screen up to 600   when screen from 900   when screen 600 to 900   when less motion   when touch   when mouse   when dark   when printing")) };
                    out.push(Part::When(c, self.block("when", ln)?));
                }
                "rule" if rest.starts_with(['"', '\'']) => {
                    let Some((c, "")) = quoted(rest) else { return Err(dg(ln, "`rule` needs one piece of text.", "like: rule \"@layer base\"")) };
                    out.push(Part::When(c.to_string(), self.block("rule", ln)?));
                }
                "typeface" if rest.is_empty() => out.push(Part::Face(self.block("typeface", ln)?)),
                "movement" if name_ok(rest) => {
                    let mut steps: Vec<(String, Vec<Part>)> = vec![];
                    loop {
                        let Some(row) = self.rows.get(self.at) else { return Err(dg(ln, "This `movement` never ends.", "write  end movement  after it.")) };
                        let l = self.at + 1;
                        let t = plain_line(row);
                        self.at += 1;
                        if t.is_empty() { continue }
                        if t == "end movement" { break }
                        if let Some(x) = t.strip_prefix("at ") {
                            let (x, one) = places_and_line(x);
                            let places: Vec<&str> = x.split(',').map(|p| p.trim()).collect();
                            if !places.iter().all(|p| p.parse::<f64>().map_or(false, |n| (0.0..=100.0).contains(&n))) { return Err(dg(l, format!("`at {}` should be a number from 0 (the start) to 100 (the end).", x), "like: at 50")) }
                            steps.push((places.iter().map(|p| format!("{}%", p)).collect::<Vec<_>>().join(","), vec![]));
                            if let Some(one) = one {
                                let (p, v) = line_of(one).map_err(|e| wrong(l, one, e))?;
                                steps.last_mut().unwrap().1.push(Part::Line(p, v));
                            }
                            continue;
                        }
                        let Some(s) = steps.last_mut() else { return Err(dg(l, "A movement starts with  at 0.", "write  at 0  above this line: that's how it looks at the start.")) };
                        let (p, v) = line_of(t).map_err(|e| wrong(l, t, e))?;
                        s.1.push(Part::Line(p, v));
                    }
                    out.push(Part::Move(rest.to_string(), steps));
                }
                _ => {
                    if let Some(w) = t.strip_prefix("look ").filter(|w| !w.contains(' ')) {
                        let near = PARTS.iter().map(|p| (far(w, p), *p)).min_by_key(|x| x.0).filter(|x| x.0 <= 2);
                        return Err(wrong(ln, t, (format!("I don't know `{}` as a part of a page.", w), match near { Some((_, p)) => format!("did you mean  look {}  ?", p), None => "use a name like  look card  or  look button , or put your own in quotes:  look \".card\"".into() })));
                    }
                    let new = easy_line(t).map_err(|e| wrong(ln, t, e))?;
                    if kind.is_empty() && !matches!(&new[..], [Part::Line(p, _)] if p.starts_with("--")) { return Err(dg(ln, format!("`{}` isn't inside a look, so I don't know what should get it.", t), "put it in one:  look \".card\"  above it and  end look  below it.")) }
                    add(&mut out, new);
                }
            }
        }
        if kind.is_empty() { Ok(out) } else { Err(dg(from, format!("This `{}` never ends.", kind), format!("write  end {}  after it.", kind))) }
    }
}
fn cut_list(s: &str) -> Vec<String> {
    let (mut out, mut now, mut deep, mut q) = (vec![], String::new(), 0, '\0');
    for c in s.chars() {
        if q != '\0' { now.push(c); if c == q { q = '\0' } continue }
        match c {
            '"' | '\'' => { q = c; now.push(c) }
            '(' | '[' => { deep += 1; now.push(c) }
            ')' | ']' => { deep -= 1; now.push(c) }
            ',' if deep == 0 => out.push(std::mem::take(&mut now).trim().to_string()),
            _ => now.push(c),
        }
    }
    out.push(now.trim().to_string());
    out
}
fn put(parts: &[Part], sel: Option<&str>, out: &mut String) {
    let mut open = false;
    for p in parts {
        if let Part::Line(n, v) = p {
            if !open {
                open = true;
                out.push_str(sel.unwrap_or(":root"));
                out.push('{');
            } else {
                out.push(';');
            }
            out.push_str(&format!("{}:{}", n, v));
            continue;
        }
        if open { open = false; out.push_str("}\n") }
        match p {
            Part::Look(s, inside) => {
                let s = match sel {
                    None => s.clone(),
                    // inside another look: & is the outer one
                    Some(o) => cut_list(o).iter().flat_map(|o| cut_list(s).into_iter().map(move |x| if x.contains('&') { x.replace('&', o) } else { format!("{} {}", o, x) })).collect::<Vec<_>>().join(", "),
                };
                put(inside, Some(&s), out);
            }
            Part::When(c, inside) => {
                out.push_str(c);
                // @view-transition has lines of its own, without a name in front
                if sel.is_none() && !c.starts_with("@media") && !c.starts_with("@supports") && inside.iter().all(|p| matches!(p, Part::Line(..))) {
                    out.push('{');
                    lines(inside, out);
                    out.push_str("}\n");
                } else {
                    out.push_str("{\n");
                    put(inside, sel, out);
                    out.push_str("}\n");
                }
            }
            Part::Move(n, steps) => {
                out.push_str(&format!("@keyframes {}{{", n));
                for (at, inside) in steps {
                    out.push_str(at);
                    out.push('{');
                    lines(inside, out);
                    out.push('}');
                }
                out.push_str("}\n");
            }
            Part::Face(inside) => {
                out.push_str("@font-face{");
                lines(inside, out);
                out.push_str("}\n");
            }
            Part::Line(..) => {}
        }
    }
    if open { out.push_str("}\n") }
}
fn lines(parts: &[Part], out: &mut String) {
    let all: Vec<String> = parts.iter().filter_map(|p| if let Part::Line(n, v) = p { Some(format!("{}:{}", n, v)) } else { None }).collect();
    out.push_str(&all.join(";"));
}
pub fn to_css(src: &str) -> Result<String, Diag> {
    let parts = Reader { rows: src.lines().collect(), at: 0 }.block("", 0)?;
    let mut out = String::new();
    put(&parts, None, &mut out);
    for (n, steps) in MOVES {
        if out.contains(&format!("animation:{} ", n)) { out.push_str(&format!("@keyframes {}{{{}}}\n", n, steps)) }
    }
    Ok(out)
}
fn opens(l: &str) -> bool {
    l.starts_with("look \"") || l.starts_with("look '") || names_part(l) || l == "typeface" || l.starts_with("movement ") && name_ok(l[9..].trim()) || l.strip_prefix("when ").map_or(false, |w| when(plain_line(w)).is_some()) || l.starts_with("rule \"@")
}
// a file with only looks in it, for   style "looks/card.lak"
pub fn only_looks(src: &str) -> bool {
    // a page can start with its own looks
    const PROGRAM: &[&str] = &["page", "function", "import", "live", "saved", "loop", "if", "thing", "style", "print", "start", "always", "on", "every", "remember", "fixed", "head", "app"];
    if src.lines().any(|l| PROGRAM.iter().any(|w| l.strip_prefix(w).map_or(false, |r| r.is_empty() || r.starts_with([' ', '('])))) { return false }
    let mut it = src.lines().map(plain_line).filter(|l| !l.is_empty());
    loop {
        match it.next() {
            None => return false,
            Some(l) if opens(l) => return true,
            // names for values can come first:  orange = #ff6b00
            Some(l) if l.split_once(" = ").map_or(false, |x| name_ok(x.0)) => {}
            _ => return false,
        }
    }
}
// looks written in a page itself: they're taken out (the lines stay, empty), and come back as CSS
pub fn lift(src: &str) -> Result<(String, String), Diag> {
    let paged = src.lines().any(|l| l.starts_with("page ") || l.trim_end() == "page");
    if !src.lines().any(|l| l.starts_with("look \"") || l.starts_with("look '") || l.starts_with("movement ") || paged && l.starts_with("look ")) {
        return Ok((src.to_string(), String::new()));
    }
    let rows: Vec<&str> = src.lines().collect();
    let (mut left, mut css) = (String::new(), String::new());
    let mut i = 0;
    while i < rows.len() {
        // look crad   ...   end look     is a look too, with a mistake in it
        let odd = paged && rows[i].strip_prefix("look ").map_or(false, |w| !w.contains([' ', '=', '(', '.']) && !w.starts_with(['"', '\'']) && rows[i..].iter().any(|r| r.trim_end() == "end look"));
        if !odd && (!opens(rows[i].trim_end()) || !paged && names_part(rows[i])) {
            left.push_str(rows[i]);
            left.push('\n');
            i += 1;
            continue;
        }
        // one at a time, so the words of the program around it are never read as a look
        let word = rows[i].split(' ').next().unwrap().trim_end();
        let one = word == "look" && one_line(rows[i]);
        let end = format!("end {}", word);
        let z = if one { i } else { match (i + 1..rows.len()).find(|k| rows[*k].trim_end() == end) { Some(z) => z, None => return Err(dg(i + 1, format!("This `{}` never ends.", word), format!("write  {}  after it, at the start of a line.", end))) } };
        css.push_str(&to_css(&rows[i..=z].join("\n")).map_err(|mut d| { d.line += i; d })?);
        left.push_str(&"\n".repeat(z + 1 - i));
        i = z + 1;
    }
    Ok((left, css))
}

// ---- the other way: CSS as Lakerek ----
struct Css { c: Vec<char>, at: usize, out: String }
fn tidy(t: &str) -> String {
    let mut out = String::new();
    let mut q = '\0';
    let c: Vec<char> = t.chars().collect();
    let mut i = 0;
    while i < c.len() {
        if q != '\0' {
            out.push(c[i]);
            if c[i] == '\\' && i + 1 < c.len() { i += 1; out.push(c[i]) } else if c[i] == q { q = '\0' }
        } else if c[i] == '/' && c.get(i + 1) == Some(&'*') {
            while i < c.len() && !(c[i] == '*' && c.get(i + 1) == Some(&'/')) { i += 1 }
            i += 1;
        } else if c[i].is_whitespace() {
            if !out.ends_with(' ') { out.push(' ') }
        } else {
            if c[i] == '"' || c[i] == '\'' { q = c[i] }
            out.push(c[i]);
        }
        i += 1;
    }
    out.trim().replace("( ", "(").replace(" )", ")")
}
fn unfill(v: &str) -> String {
    let Some(a) = v.find("var(--") else { return v.to_string() };
    let mut deep = 0;
    for (i, c) in v[a..].char_indices() {
        match c { '(' => deep += 1, ')' => { deep -= 1; if deep == 0 {
            let inside = &v[a + 6..a + i];
            let made = match inside.split_once(',') {
                Some((n, o)) => format!("{{{} or {}}}", n.trim(), unfill(o.trim())),
                None => format!("{{{}}}", inside.trim()),
            };
            return format!("{}{}{}", &v[..a], made, unfill(&v[a + i + 1..]));
        } } _ => {} }
    }
    v.to_string()
}
fn say_line(p: &str, v: &str) -> String {
    let v = tidy(v);
    if let Some(n) = p.strip_prefix("--") {
        return format!("{} = {}", n, unfill(&v));
    }
    let p = p.to_lowercase();
    let (body, must) = match v.rfind("!important").or_else(|| v.rfind("! important")) { Some(k) => (v[..k].trim(), " important"), None => (v.as_str(), "") };
    let want = (p.clone(), fill(&glue(&pieces(&unfill(body)))) + if must.is_empty() { "" } else { " !important" });
    let mut bits = pieces(&unfill(body));
    if dots(&p) {
        for b in bits.iter_mut() {
            if let Some(n) = b.strip_suffix("px") { if bare(n) { *b = n.to_string() } }
        }
    }
    let said = EASY.iter().find(|e| e.1 == p).map_or_else(|| p.trim_start_matches('-').replace('-', " "), |e| e.0.to_string());
    let easy = format!("{} {}{}", said, glue(&bits), must);
    if line_of(&easy).ok().as_ref() == Some(&want) && plain_line(&easy) == easy {
        return easy;
    }
    format!("{}: {}{}", p, glue(&pieces(&unfill(body))), must)
}
fn say_when(t: &str) -> String {
    let bits: Vec<&str> = t.split(" and ").map(|x| x.trim()).collect();
    let num = |b: &str, k: &str| b.strip_prefix(&format!("({}:", k)).and_then(|x| x.strip_suffix(')')).map(|x| x.trim().strip_suffix("px").unwrap_or(x.trim()).to_string());
    let (mut up, mut from, mut out) = (None, None, vec![]);
    for b in &bits {
        if let (Some(n), None) = (num(b, "max-width"), &up) { up = Some(n); continue }
        if let (Some(n), None) = (num(b, "min-width"), &from) { from = Some(n); continue }
        out.push(if let Some(n) = num(b, "max-height") { format!("screen height up to {}", n) } else if let Some(n) = num(b, "min-height") { format!("screen height from {}", n) } else {
            match b.replace(": ", ":").as_str() {
                "(prefers-reduced-motion:reduce)" => "less motion".into(),
                "(prefers-reduced-motion:no-preference)" => "any motion".into(),
                "(pointer:coarse)" => "touch".into(),
                "(hover:hover)" => "mouse".into(),
                "(hover:none)" => "no mouse".into(),
                "(prefers-color-scheme:dark)" => "dark".into(),
                "(prefers-color-scheme:light)" => "light".into(),
                "print" => "printing".into(),
                _ => format!("\"{}\"", b),
            }
        });
    }
    match (from, up) {
        (Some(a), Some(b)) => out.insert(0, format!("screen {} to {}", a, b)),
        (Some(a), None) => out.insert(0, format!("screen from {}", a)),
        (None, Some(b)) => out.insert(0, format!("screen up to {}", b)),
        _ => {}
    }
    let easy = out.join(" and ");
    if when(&easy).is_some() { easy } else { format!("\"{}\"", t) }
}
impl Css {
    fn row(&mut self, deep: usize, t: &str) {
        if !t.is_empty() { self.out.push_str(&"  ".repeat(deep)) }
        self.out.push_str(t);
        self.out.push('\n');
    }
    // up to the next { ; or } that isn't in quotes or ( )
    fn until(&mut self) -> (String, char) {
        let (from, mut deep, mut q) = (self.at, 0, '\0');
        while self.at < self.c.len() {
            let c = self.c[self.at];
            if q != '\0' {
                if c == '\\' { self.at += 1 } else if c == q { q = '\0' }
            } else if c == '/' && self.c.get(self.at + 1) == Some(&'*') {
                while self.at < self.c.len() && !(self.c[self.at] == '*' && self.c.get(self.at + 1) == Some(&'/')) { self.at += 1 }
                self.at += 1;
            } else {
                match c {
                    '"' | '\'' => q = c,
                    '(' => deep += 1,
                    ')' => deep -= 1,
                    '{' | ';' | '}' if deep <= 0 => { let t: String = self.c[from..self.at].iter().collect(); if c != '}' { self.at += 1 } return (t, c) }
                    _ => {}
                }
            }
            self.at += 1;
        }
        (self.c[from..].iter().collect(), '\0')
    }
    fn note(&mut self, deep: usize, same_line: bool) {
        let from = self.at + 2;
        while self.at < self.c.len() && !(self.c[self.at] == '*' && self.at >= from && self.c.get(self.at + 1) == Some(&'/')) { self.at += 1 }
        let t: String = self.c[from.min(self.c.len())..self.at.min(self.c.len())].iter().collect();
        self.at = (self.at + 2).min(self.c.len());
        let rows: Vec<String> = t.lines().map(|l| l.trim().trim_start_matches('*').trim().trim_matches(|c| "=-─═".contains(c)).trim().to_string()).filter(|l| !l.is_empty()).collect();
        if same_line && rows.len() == 1 && self.out.ends_with('\n') {
            self.out.pop();
            self.out.push_str(&format!("   # {}\n", rows[0]));
            return;
        }
        for r in rows { self.row(deep, &format!("# {}", r)) }
    }
    // gives the lines it held when they're all simple ones
    fn block(&mut self, deep: usize, top: bool) -> Result<(), String> {
        let mut gap = false;
        let mut after = false;      // a line just ended, and nothing started a new one yet
        loop {
            let mut rows = 0;
            while self.at < self.c.len() && self.c[self.at].is_whitespace() { if self.c[self.at] == '\n' { rows += 1 } self.at += 1 }
            if rows > 0 { after = false }
            if self.at >= self.c.len() { return if top { Ok(()) } else { Err("a  {  that never closes".into()) } }
            if self.c[self.at] == '}' {
                if top { return Err("a  }  too many".into()) }
                self.at += 1;
                return Ok(());
            }
            if self.c[self.at] == ';' { self.at += 1; continue }
            if top && gap && !after { self.row(0, ""); gap = false }
            if self.c[self.at] == '/' && self.c.get(self.at + 1) == Some(&'*') {
                self.note(deep, after);
                continue;
            }
            let (t, end) = self.until();
            let t = tidy(&t);
            if end != '{' {
                if t.is_empty() { continue }
                if t.starts_with('@') { return Err(format!("`{}`: put that file's looks in this one", t)) }
                let Some((p, v)) = t.split_once(':') else { return Err(format!("`{}` has no  :  in it", t)) };
                if v.trim().is_empty() { continue }
                let l = say_line(p.trim(), v.trim());
                self.row(deep, &l);
                after = true;
                continue;
            }
            gap = true;
            if t == "@font-face" {
                self.row(deep, "typeface");
                self.block(deep + 1, false)?;
                self.row(deep, "end typeface");
            } else if let Some(n) = t.strip_prefix("@keyframes ").or_else(|| t.strip_prefix("@-webkit-keyframes ")) {
                self.row(deep, &format!("movement {}", n.trim()));
                loop {
                    while self.at < self.c.len() && self.c[self.at].is_whitespace() { self.at += 1 }
                    if self.at >= self.c.len() { return Err("a movement that never ends".into()) }
                    if self.c[self.at] == '}' { self.at += 1; break }
                    if self.c[self.at] == '/' { self.note(deep + 1, false); continue }
                    let (at, _) = self.until();
                    let at = tidy(&at).split(',').map(|x| match x.trim() { "from" => "0".to_string(), "to" => "100".into(), x => x.trim_end_matches('%').into() }).collect::<Vec<_>>().join(", ");
                    let from = self.out.len();
                    self.row(deep + 1, &format!("at {}", at));
                    let inside = self.out.len();
                    self.block(deep + 2, false)?;
                    self.one_line(from, inside);
                }
                self.row(deep, "end movement");
            } else if let Some(c) = t.strip_prefix("@media ").or_else(|| t.strip_prefix("@media")) {
                self.row(deep, &format!("when {}", say_when(c.trim())));
                self.block(deep + 1, false)?;
                self.row(deep, "end when");
            } else if let Some(c) = t.strip_prefix("@supports ") {
                self.row(deep, &format!("when able \"{}\"", c.replace('"', "'")));
                self.block(deep + 1, false)?;
                self.row(deep, "end when");
            } else if t.starts_with('@') {
                self.row(deep, &format!("rule \"{}\"", t.replace('"', "'")));
                self.block(deep + 1, false)?;
                self.row(deep, "end rule");
            } else {
                let t = if t.contains('"') && t.contains('\'') { t.replace('\'', "\"") } else { t };
                let q = if t.contains('"') { '\'' } else { '"' };
                let from = self.out.len();
                self.row(deep, &format!("look {}{}{}", q, t, q));
                let inside = self.out.len();
                self.block(deep + 1, false)?;
                if inside == self.out.len() { self.out.truncate(from); continue }
                if !self.one_line(from, inside) { self.row(deep, "end look") }
            }
        }
    }
    // a look with one line in it goes on one line
    fn one_line(&mut self, from: usize, inside: usize) -> bool {
        let t = self.out[inside..].to_string();
        let l = t.trim();
        if t.lines().count() != 1 || l.starts_with('#') || l.starts_with("look ") || l.contains("   # ") || inside - from + l.len() > 110 || l.starts_with(|c: char| c.is_ascii_digit()) { return false }
        self.out.truncate(inside - 1);
        self.out.push_str(&format!(", {}\n", l));
        true
    }
}
pub fn from_css(css: &str) -> Result<String, String> {
    let mut c = Css { c: css.replace("\r\n", "\n").trim_start_matches('\u{feff}').chars().collect(), at: 0, out: String::new() };
    c.block(0, true)?;
    let made = c.out;
    to_css(&made).map_err(|d| format!("line {} of what I made: {} ({})", d.line, d.msg, made.lines().nth(d.line.max(1) - 1).unwrap_or("").trim()))?;
    Ok(neat(&made))
}

// ---- lakerek format ----
pub fn neat(src: &str) -> String {
    let (mut out, mut deep, mut blank) = (String::new(), 0usize, false);
    let mut step = false;       // inside  at 50  of a movement
    for l in src.lines() {
        let t = l.trim();
        if t.is_empty() {
            if !out.is_empty() && !blank { out.push('\n') }
            blank = true;
            continue;
        }
        blank = false;
        let p = plain_line(t);
        if p.starts_with("end ") { deep = deep.saturating_sub(1); step = false }
        let at = p.starts_with("at ") && !p.contains(" = ");
        let d = deep + (step && !at) as usize;
        out.push_str(&"  ".repeat(d));
        out.push_str(t);
        out.push('\n');
        if at { step = places_and_line(&p[3..]).1.is_none() }
        let one = one_line(p);
        if opens(p) && !one { deep += 1 }
    }
    while out.ends_with("\n\n") { out.pop(); }
    out
}
// a program with looks in it: `tidy` gets the program without them, and they go back in their own places
pub fn neat_around(src: &str, tidy: impl Fn(&str) -> String) -> String {
    let rows: Vec<&str> = src.lines().collect();
    let (mut left, mut kept) = (String::new(), vec![]);
    let mut i = 0;
    while i < rows.len() {
        let l = rows[i].trim_end();
        let word = l.split(' ').next().unwrap_or("");
        if matches!(word, "look" | "movement" | "typeface" | "rule") && opens(l) {
            let one = word == "look" && one_line(l);
            if let Some(z) = if one { Some(i) } else { (i + 1..rows.len()).find(|k| rows[*k].trim_end() == format!("end {}", word)) } {
                left.push_str(&format!("# lakerek look number {} #\n", kept.len()));
                kept.push(neat(&rows[i..=z].join("\n")));
                i = z + 1;
                continue;
            }
        }
        left.push_str(rows[i]);
        left.push('\n');
        i += 1;
    }
    if kept.is_empty() { return tidy(src) }
    let mut out = tidy(&left);
    for (n, k) in kept.iter().enumerate() { out = out.replacen(&format!("# lakerek look number {} #\n", n), k, 1) }
    out
}
// every look a page uses:  the ones in files, and the ones written in the page itself
pub fn read(path: &std::path::Path) -> Result<String, String> {
    let src = std::fs::read_to_string(path).map_err(|_| format!("I can't find the look \"{}\".\nWhat to do: check the name after `style`. It's looked for next to the page.", path.display()))?;
    to_css(&src.replace("\r\n", "\n")).map_err(|d| format!("{}, line {}: {}\nWhat to do: {}", path.display(), d.line, d.msg, d.fix))
}
