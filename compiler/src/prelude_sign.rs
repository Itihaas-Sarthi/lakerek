// ---- signing in with the company's own account (Microsoft, Google, Okta, Keycloak...), and keys of your own ----
// A sign-in service gives people a signed token. This checks the mark with the service's public keys: RS256 and ES256.
type Big = Vec<u32>; // the smallest part first
fn big(b: &[u8]) -> Big {
    let mut v: Big = b.rchunks(4).map(|c| c.iter().fold(0, |a, x| a << 8 | *x as u32)).collect();
    big_trim(&mut v);
    v
}
fn big_trim(v: &mut Big) { while v.last() == Some(&0) { v.pop(); } }
fn big_bytes(v: &Big, n: usize) -> Vec<u8> {
    let mut out: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
    out.resize(n.max(out.len()), 0);
    out.reverse();
    out[out.len() - n..].to_vec()
}
fn big_cmp(a: &Big, b: &Big) -> std::cmp::Ordering { a.len().cmp(&b.len()).then_with(|| a.iter().rev().cmp(b.iter().rev())) }
fn big_less(a: &Big, b: &Big) -> bool { big_cmp(a, b) == std::cmp::Ordering::Less }
fn big_add(a: &Big, b: &Big) -> Big {
    let (mut out, mut c) = (Vec::with_capacity(a.len().max(b.len()) + 1), 0u64);
    for i in 0..a.len().max(b.len()) {
        c += *a.get(i).unwrap_or(&0) as u64 + *b.get(i).unwrap_or(&0) as u64;
        out.push(c as u32);
        c >>= 32;
    }
    if c > 0 { out.push(c as u32); }
    out
}
fn big_sub(a: &Big, b: &Big) -> Big {
    let (mut out, mut c) = (Vec::with_capacity(a.len()), 0i64);
    for i in 0..a.len() {
        c += a[i] as i64 - *b.get(i).unwrap_or(&0) as i64;
        out.push(c as u32);
        c >>= 32;
    }
    big_trim(&mut out);
    out
}
fn big_mul(a: &Big, b: &Big) -> Big {
    let mut out = vec![0u32; a.len() + b.len()];
    for (i, x) in a.iter().enumerate() {
        let mut c = 0u64;
        for (j, y) in b.iter().enumerate() {
            c += out[i + j] as u64 + *x as u64 * *y as u64;
            out[i + j] = c as u32;
            c >>= 32;
        }
        out[i + b.len()] = c as u32;
    }
    big_trim(&mut out);
    out
}
// what's left after dividing (Knuth's way)
fn big_rem(a: &Big, m: &Big) -> Big {
    if big_less(a, m) {
        return a.clone();
    }
    let n = m.len();
    if n == 1 {
        let r = a.iter().rev().fold(0u64, |r, x| (r << 32 | *x as u64) % m[0] as u64);
        let mut v = vec![r as u32];
        big_trim(&mut v);
        return v;
    }
    let s = m[n - 1].leading_zeros();
    let up = |v: &Big| -> Big {
        let mut o = Vec::with_capacity(v.len() + 1);
        let mut c = 0u64;
        for x in v {
            c |= (*x as u64) << s;
            o.push(c as u32);
            c >>= 32;
        }
        o.push(c as u32);
        o
    };
    let v = up(m);
    let mut u = up(a);
    let (h, l) = (v[n - 1] as u64, v[n - 2] as u64);
    for j in (0..u.len() - n).rev() {
        let top = (u[j + n] as u64) << 32 | u[j + n - 1] as u64;
        let (mut q, mut r) = (top / h, top % h);
        while q >> 32 != 0 || q * l > (r << 32 | u[j + n - 2] as u64) {
            q -= 1;
            r += h;
            if r >> 32 != 0 { break; }
        }
        let (mut c, mut b) = (0u64, 0i64);
        for i in 0..n {
            c += q * v[i] as u64;
            b += u[i + j] as i64 - (c as u32) as i64;
            u[i + j] = b as u32;
            b >>= 32;
            c >>= 32;
        }
        b += u[j + n] as i64 - c as i64;
        u[j + n] = b as u32;
        if b < 0 {
            let mut c = 0u64;
            for i in 0..n {
                c += u[i + j] as u64 + v[i] as u64;
                u[i + j] = c as u32;
                c >>= 32;
            }
            u[j + n] = (u[j + n] as u64 + c) as u32;
        }
    }
    u.truncate(n);
    if s > 0 {
        for i in 0..n {
            u[i] = u[i] >> s | if i + 1 < n { u[i + 1] << (32 - s) } else { 0 };
        }
    }
    big_trim(&mut u);
    u
}
fn big_pow(a: &Big, e: &Big, m: &Big) -> Big {
    let (mut out, a): (Big, Big) = (vec![1], big_rem(a, m));
    for i in (0..e.len() * 32).rev() {
        out = big_rem(&big_mul(&out, &out), m);
        if e[i / 32] >> (i % 32) & 1 == 1 {
            out = big_rem(&big_mul(&out, &a), m);
        }
    }
    out
}
fn sha_raw(d: &[u8]) -> [u8; 32] { sha_from(sha_start().h, 0, d) }
fn rsa_ok(n: &[u8], e: &[u8], msg: &[u8], sig: &[u8]) -> bool {
    let (n, e, s) = (big(n), big(e), big(sig));
    let size = n.len() * 4;
    if n.len() < 64 || n.len() > 256 || e.is_empty() || e.len() > 2 || sig.len() != size || !big_less(&s, &n) {
        return false; // shorter than 2048 bits isn't safe any more
    }
    let got = big_bytes(&big_pow(&s, &e, &n), size);
    let mut want = vec![0, 1];
    want.resize(size - 52, 255);
    want.extend([0, 0x30, 0x31, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01, 0x05, 0x00, 0x04, 0x20]);
    want.extend(sha_raw(msg));
    got == want
}
// the curve P-256
struct Curve { p: Big, n: Big, b: Big, g: (Big, Big) }
fn hexed(t: &str) -> Big { big(&(0..t.len() / 2).map(|i| u8::from_str_radix(&t[i * 2..i * 2 + 2], 16).unwrap()).collect::<Vec<_>>()) }
fn curve() -> &'static Curve {
    static C: std::sync::OnceLock<Curve> = std::sync::OnceLock::new();
    C.get_or_init(|| Curve {
        p: hexed("ffffffff00000001000000000000000000000000ffffffffffffffffffffffff"),
        n: hexed("ffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551"),
        b: hexed("5ac635d8aa3a93e7b3ebbd55769886bc651d06b0cc53b0f63bce3c3e27d2604b"),
        g: (hexed("6b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296"), hexed("4fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5")),
    })
}
type Spot3 = (Big, Big, Big); // a point as x, y, z. z = 0 is the point at the end of the world
fn ec_mul(a: &Big, b: &Big) -> Big { big_rem(&big_mul(a, b), &curve().p) }
fn ec_sub(a: &Big, b: &Big) -> Big { let p = &curve().p; if big_less(a, b) { big_sub(&big_add(a, p), b) } else { big_sub(a, b) } }
fn ec_times(a: &Big, k: u32) -> Big { ec_mul(a, &vec![k]) }
fn ec_double(a: &Spot3) -> Spot3 {
    if a.2.is_empty() || a.1.is_empty() {
        return (vec![1], vec![1], vec![]);
    }
    let (zz, yy) = (ec_mul(&a.2, &a.2), ec_mul(&a.1, &a.1));
    let s = ec_times(&ec_mul(&a.0, &yy), 4);
    let m = ec_times(&ec_mul(&ec_sub(&a.0, &zz), &big_rem(&big_add(&a.0, &zz), &curve().p)), 3);
    let x = ec_sub(&ec_mul(&m, &m), &ec_times(&s, 2));
    let y = ec_sub(&ec_mul(&m, &ec_sub(&s, &x)), &ec_times(&ec_mul(&yy, &yy), 8));
    (x, y, ec_times(&ec_mul(&a.1, &a.2), 2))
}
fn ec_add(a: &Spot3, b: &Spot3) -> Spot3 {
    if a.2.is_empty() { return b.clone(); }
    if b.2.is_empty() { return a.clone(); }
    let (za, zb) = (ec_mul(&a.2, &a.2), ec_mul(&b.2, &b.2));
    let (ua, ub) = (ec_mul(&a.0, &zb), ec_mul(&b.0, &za));
    let (sa, sb) = (ec_mul(&ec_mul(&a.1, &zb), &b.2), ec_mul(&ec_mul(&b.1, &za), &a.2));
    if ua == ub {
        return if sa == sb { ec_double(a) } else { (vec![1], vec![1], vec![]) };
    }
    let (h, r) = (ec_sub(&ub, &ua), ec_sub(&sb, &sa));
    let hh = ec_mul(&h, &h);
    let (hhh, v) = (ec_mul(&h, &hh), ec_mul(&ua, &hh));
    let x = ec_sub(&ec_sub(&ec_mul(&r, &r), &hhh), &ec_times(&v, 2));
    let y = ec_sub(&ec_mul(&r, &ec_sub(&v, &x)), &ec_mul(&sa, &hhh));
    (x, y, ec_mul(&ec_mul(&a.2, &b.2), &h))
}
fn ec_ok(x: &[u8], y: &[u8], msg: &[u8], sig: &[u8]) -> bool {
    let c = curve();
    if x.len() != 32 || y.len() != 32 || sig.len() != 64 {
        return false;
    }
    let (qx, qy, r, s) = (big(x), big(y), big(&sig[..32]), big(&sig[32..]));
    let good = |v: &Big| !v.is_empty() && big_less(v, &c.n);
    // the key has to be on the curve:  y*y = x*x*x - 3x + b
    let right = big_rem(&big_add(&ec_sub(&ec_mul(&ec_mul(&qx, &qx), &qx), &ec_times(&qx, 3)), &c.b), &c.p);
    if !good(&r) || !good(&s) || !big_less(&qx, &c.p) || !big_less(&qy, &c.p) || ec_mul(&qy, &qy) != right {
        return false;
    }
    let w = big_pow(&s, &big_sub(&c.n, &vec![2]), &c.n);
    let (u1, u2) = (big_rem(&big_mul(&big(&sha_raw(msg)), &w), &c.n), big_rem(&big_mul(&r, &w), &c.n));
    let (g, q) = ((c.g.0.clone(), c.g.1.clone(), vec![1]), (qx, qy, vec![1]));
    let both = ec_add(&g, &q);
    let bit = |v: &Big, i: usize| v.get(i / 32).map_or(0, |x| x >> (i % 32) & 1);
    let mut at: Spot3 = (vec![1], vec![1], vec![]);
    for i in (0..256).rev() {
        at = ec_double(&at);
        match (bit(&u1, i), bit(&u2, i)) {
            (1, 1) => at = ec_add(&at, &both),
            (1, 0) => at = ec_add(&at, &g),
            (0, 1) => at = ec_add(&at, &q),
            _ => {}
        }
    }
    if at.2.is_empty() {
        return false;
    }
    let zi = big_pow(&at.2, &big_sub(&c.p, &vec![2]), &c.p);
    big_rem(&ec_mul(&at.0, &ec_mul(&zi, &zi)), &c.n) == r
}
fn b64u(d: &[u8]) -> String { b64(d).replace(['\r', '\n', '='], "").replace('+', "-").replace('/', "_") }
fn unb64u(t: &str) -> Vec<u8> {
    let (mut out, mut have, mut n) = (Vec::new(), 0u32, 0);
    for c in t.trim_end_matches('=').bytes() {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'-' => 62, b'_' => 63, _ => return vec![] };
        have = have << 6 | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((have >> n) as u8);
            have &= (1 << n) - 1;
        }
    }
    out
}

struct SignKey { id: String, kind: &'static str, a: Vec<u8>, b: Vec<u8> }
#[derive(Default)]
struct Service { from: String, app: String, keys: Vec<SignKey>, read: Option<std::time::Instant> }
static SERVICES: std::sync::Mutex<Vec<Service>> = std::sync::Mutex::new(Vec::new());
static OWN_KEY: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
thread_local! {
    static AS_SOMEONE: RefCell<Option<J>> = const { RefCell::new(None) }; // pretend_sign_in, in a test
    static LAST_SIGN: RefCell<(String, Option<J>)> = const { RefCell::new((String::new(), None)) };
}
fn part<'a>(j: &'a J, n: &str) -> Option<&'a J> { match j { J::Obj(v) => v.iter().find(|x| x.0 == n).map(|x| &x.1), _ => None } }
fn part_text(j: &J, n: &str) -> String { match part(j, n) { Some(J::Str(s)) => s.clone(), _ => String::new() } }

// sign_in_with "https://login.example.com", "my-app"
fn w_sign_in_with(line: usize, from: &str, app: &str) {
    let from = from.trim().trim_end_matches('/').to_string();
    let here = ["http://localhost", "http://127.0.0.1"].iter().any(|h| from == *h || from.starts_with(&format!("{}:", h)) || from.starts_with(&format!("{}/", h)));
    if !from.starts_with("https://") && !here {
        die(line, format!("\"{}\" isn't the address of a sign-in service.", from), "it starts with https://  like: sign_in_with \"https://accounts.google.com\", \"my-app-id\"");
    }
    if app.trim().is_empty() {
        die(line, "Say which app the tokens are for.".into(), "without it, a token someone got for another app would work here too. Like: sign_in_with \"https://accounts.google.com\", \"my-app-id\"");
    }
    SERVICES.lock().unwrap_or_else(|e| e.into_inner()).push(Service { from, app: app.trim().to_string(), ..Default::default() });
}
fn w_sign_in_key(line: usize, key: &str) {
    if key.trim().len() < 32 {
        die(line, "This key is too short to be safe.".into(), "use 32 letters or more, kept out of the program: make one with  print(secret(40)) , put it in secrets.txt, and read it with  setting(\"SIGN_KEY\")");
    }
    *OWN_KEY.lock().unwrap_or_else(|e| e.into_inner()) = key.trim().to_string();
}
fn unix_now() -> f64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()) }
// make_token("asha@example.com", "admin, stock", 60)
fn w_make_token(line: usize, who: &str, roles: &str, minutes: f64) -> String {
    let key = OWN_KEY.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if key.is_empty() {
        die(line, "There's no key to sign with yet.".into(), "give one first:  sign_in_key(setting(\"SIGN_KEY\"))");
    }
    if !(minutes > 0.0) {
        die(line, "A token has to last longer than 0 minutes.".into(), "like: make_token(\"asha@example.com\", \"admin\", 60)");
    }
    let now = unix_now().floor();
    let roles: Vec<String> = roles.split(',').map(|r| r.trim()).filter(|r| !r.is_empty()).map(jquote).collect();
    let body = format!("{{\"sub\":{},\"roles\":[{}],\"iat\":{},\"exp\":{}}}", jquote(who), roles.join(","), now, (now + minutes * 60.0).floor());
    let t = format!("{}.{}", b64u(b"{\"alg\":\"HS256\",\"typ\":\"JWT\"}"), b64u(body.as_bytes()));
    format!("{}.{}", t, b64u(&hmac(&hmac_key(key.as_bytes()), t.as_bytes())))
}
fn read_keys(from: &str) -> Result<Vec<SignKey>, String> {
    // web_get stops the program when it can't get there, so this one is asked inside a try
    let get = |u: &str| -> Result<J, String> {
        TRY_DEPTH.with(|d| d.set(d.get() + 1));
        let r = std::panic::catch_unwind(|| web_get(u, None, "", 0));
        TRY_DEPTH.with(|d| d.set(d.get() - 1));
        r.map_err(|_| PROBLEM.with(|p| p.borrow().clone())).and_then(|t| jparse(&t).ok_or_else(|| format!("{} didn't answer with JSON", u)))
    };
    let about = get(&format!("{}/.well-known/openid-configuration", from))?;
    if part_text(&about, "issuer").trim_end_matches('/') != from {
        return Err(format!("{} says it's another sign-in service", from));
    }
    let at = part_text(&about, "jwks_uri");
    if !at.starts_with("https://") && !from.starts_with("http://") {
        return Err(format!("{} gives its keys over a line that isn't private", from));
    }
    let Some(J::Arr(all)) = part(&get(&at)?, "keys").map(|k| match k { J::Arr(v) => J::Arr(v.clone()), _ => J::Null }) else { return Err(format!("{} gives no keys", from)) };
    Ok(all.iter().filter(|k| matches!(part_text(k, "use").as_str(), "" | "sig")).filter_map(|k| {
        let get = |n: &str| unb64u(&part_text(k, n));
        let id = part_text(k, "kid");
        match (part_text(k, "kty").as_str(), part_text(k, "crv").as_str()) {
            ("RSA", _) => Some(SignKey { id, kind: "RS256", a: get("n"), b: get("e") }),
            ("EC", "P-256") => Some(SignKey { id, kind: "ES256", a: get("x"), b: get("y") }),
            _ => None,
        }
    }).collect())
}
// who a token belongs to, or why it isn't any good. Never tells the visitor more than that
fn read_token(t: &str) -> Result<J, String> {
    let ps: Vec<&str> = t.split('.').collect();
    if ps.len() != 3 || t.len() > 16_000 {
        return Err("not a token".into());
    }
    let j = |p: &str| String::from_utf8(unb64u(p)).ok().and_then(|t| jparse(&t)).ok_or("not a token".to_string());
    let (head, body) = (j(ps[0])?, j(ps[1])?);
    let (how, id, sig) = (part_text(&head, "alg"), part_text(&head, "kid"), unb64u(ps[2]));
    let msg = format!("{}.{}", ps[0], ps[1]);
    let num = |n: &str| match part(&body, n) { Some(J::Num(x)) => Some(*x), _ => None };
    if how == "HS256" {
        let key = OWN_KEY.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if key.is_empty() || !same_bytes(&hmac(&hmac_key(key.as_bytes()), msg.as_bytes()), &sig) {
            return Err("the mark is wrong".into());
        }
    } else if how == "RS256" || how == "ES256" {
        let from = part_text(&body, "iss").trim_end_matches('/').to_string();
        let at = { let s = SERVICES.lock().unwrap_or_else(|e| e.into_inner()); s.iter().position(|s| s.from == from) };
        let Some(at) = at else { return Err("it comes from a sign-in service this program doesn't use".into()) };
        let ok = |s: &Service| s.keys.iter().filter(|k| k.kind == how && (k.id == id || id.is_empty())).any(|k| if how == "RS256" { rsa_ok(&k.a, &k.b, msg.as_bytes(), &sig) } else { ec_ok(&k.a, &k.b, msg.as_bytes(), &sig) });
        // the keys are kept for an hour. A key nobody has seen before may be new, so then they're read again, once a minute at most
        let (stale, new) = { let s = SERVICES.lock().unwrap_or_else(|e| e.into_inner()); let s = &s[at]; (s.read.map_or(true, |t| t.elapsed().as_secs() > 3600), !s.keys.iter().any(|k| k.id == id) && s.read.map_or(true, |t| t.elapsed().as_secs() > 60)) };
        if stale || new {
            let got = read_keys(&from);
            let mut s = SERVICES.lock().unwrap_or_else(|e| e.into_inner());
            match got {
                Ok(k) => { s[at].keys = k; s[at].read = Some(std::time::Instant::now()); }
                Err(e) if s[at].keys.is_empty() => return Err(format!("!{}", e)),
                Err(_) => s[at].read = Some(std::time::Instant::now()),
            }
        }
        let s = SERVICES.lock().unwrap_or_else(|e| e.into_inner());
        if !ok(&s[at]) {
            return Err("the mark is wrong".into());
        }
        let mine = match part(&body, "aud") { Some(J::Str(a)) => *a == s[at].app, Some(J::Arr(v)) => v.iter().any(|x| matches!(x, J::Str(a) if *a == s[at].app)), _ => false };
        if !mine {
            return Err("it's for another app".into());
        }
    } else {
        return Err("it's signed in a way that isn't safe".into());
    }
    let now = unix_now();
    match num("exp") {
        Some(e) if e + 60.0 > now => {}
        Some(_) => return Err("it's too old".into()),
        None => return Err("it never ends".into()),
    }
    if num("nbf").map_or(false, |n| n > now + 60.0) {
        return Err("it doesn't count yet".into());
    }
    Ok(body)
}
fn who_signed(line: usize) -> J {
    if let Some(j) = AS_SOMEONE.with(|a| a.borrow().clone()) {
        return j;
    }
    if OWN_KEY.lock().unwrap_or_else(|e| e.into_inner()).is_empty() && SERVICES.lock().unwrap_or_else(|e| e.into_inner()).is_empty() && !TESTING.load(std::sync::atomic::Ordering::Relaxed) {
        die(line, "This program doesn't say who may sign in yet.".into(), "put  sign_in_with \"https://login.example.com\", \"my-app\"  or  sign_in_key(setting(\"SIGN_KEY\"))  above  serve");
    }
    let h = web_header("Authorization");
    let t = h.get(..7).filter(|b| b.eq_ignore_ascii_case("bearer ")).map_or("", |_| h[7..].trim()).to_string();
    if t.is_empty() {
        refuse(401.0, "Sign in first.".into(), line);
    }
    if let Some(j) = LAST_SIGN.with(|l| { let l = l.borrow(); if l.0 == t { l.1.clone() } else { None } }) {
        if matches!(part(&j, "exp"), Some(J::Num(e)) if *e + 60.0 > unix_now()) {
            return j;
        }
    }
    match read_token(&t) {
        Ok(j) => {
            LAST_SIGN.with(|l| *l.borrow_mut() = (t, Some(j.clone())));
            j
        }
        Err(e) if e.starts_with('!') => {
            write_log("problem", &format!("signing in doesn't work: {}", &e[1..]));
            refuse(503.0, "Signing in doesn't work right now. Try again in a moment.".into(), line)
        }
        Err(e) => {
            write_log("warning", &format!("a sign-in was refused: {}", e));
            refuse(401.0, "Sign in again.".into(), line)
        }
    }
}
// signed_in()  gives who it is, and  signed_in("email")  one thing about them. Without a good token the visitor gets 401
fn w_signed_in(line: usize, what: &str) -> String {
    let j = who_signed(line);
    let me = ["email", "preferred_username", "sub"].iter().map(|n| part_text(&j, n)).find(|t| !t.is_empty()).unwrap_or_default();
    WHO_IS.with(|w| *w.borrow_mut() = me.clone());
    if what.is_empty() { me } else { jdig(&j, what).map_or(String::new(), |x| x.plain()) }
}
// must_be "admin"   or   must_be "admin, manager":  any of them is enough. Everyone else gets 403
fn w_must_be(line: usize, roles: &str) {
    let j = who_signed(line);
    w_signed_in(line, "");
    let mut have: Vec<String> = Vec::new();
    for n in ["roles", "role", "groups", "permissions", "scope", "scp", "realm_access.roles"] {
        match jdig(&j, n) {
            Some(J::Str(s)) => { have.push(s.clone()); have.extend(s.split_whitespace().map(String::from)); }
            Some(J::Arr(v)) => have.extend(v.iter().filter_map(|x| match x { J::Str(s) => Some(s.clone()), _ => None })),
            _ => {}
        }
    }
    if !roles.split(',').map(|r| r.trim()).any(|r| !r.is_empty() && have.iter().any(|h| h == r)) {
        write_log("warning", &format!("{} isn't {}, and was refused", w_signed_in(line, ""), roles));
        refuse(403.0, "You're not allowed to do this.".into(), line);
    }
}
// pretend_sign_in "asha@example.com", "admin":  only in a test
fn w_pretend_sign_in(line: usize, who: &str, roles: &str) {
    if !TESTING.load(std::sync::atomic::Ordering::Relaxed) {
        die(line, "`pretend_sign_in` only works in a test.".into(), "put it between  test  and  end test");
    }
    let roles: Vec<J> = roles.split(',').map(|r| r.trim()).filter(|r| !r.is_empty()).map(|r| J::Str(r.to_string())).collect();
    AS_SOMEONE.with(|a| *a.borrow_mut() = if who.is_empty() { None } else { Some(J::Obj(vec![("sub".into(), J::Str(who.into())), ("roles".into(), J::Arr(roles))])) });
    TEST_ENDS.with(|t| t.borrow_mut().push(|| AS_SOMEONE.with(|a| *a.borrow_mut() = None)));
}
