// ---- PostgreSQL:  open_database "postgres://sam:secret@db.example.com/shop"
// It speaks to the server directly, so there's nothing to install.
#[derive(Clone, Default)]
struct PgAt { user: String, pass: String, host: String, port: u16, base: String, tls: Option<bool>, root: String }
struct Pg { s: Box<dyn Line>, at: PgAt, broken: bool }
struct PgSaid { rows: Vec<Vec<(String, J)>>, changed: f64 }

fn pg_at(url: &str) -> Result<PgAt, String> {
    let rest = url.split_once("://").map_or("", |x| x.1);
    let (rest, query) = rest.split_once('?').unwrap_or((rest, ""));
    let (who, place) = rest.rsplit_once('@').unwrap_or(("", rest));
    let (user, pass) = who.split_once(':').unwrap_or((who, ""));
    let (host, base) = place.split_once('/').unwrap_or((place, ""));
    let (host, port) = match host.rsplit_once(':') { Some((h, p)) if !p.contains(']') => (h, p.parse().map_err(|_| format!("\"{}\" isn't a port number", p))?), _ => (host, 5432) };
    let un = |t: &str| {
        let b = t.as_bytes();
        let (mut out, mut k) = (Vec::new(), 0);
        while k < b.len() {
            match (b[k], t.get(k + 1..k + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
                (b'%', Some(x)) => { out.push(x); k += 3; }
                (c, _) => { out.push(c); k += 1; }
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    };
    let mut a = PgAt { user: un(user), pass: un(pass), host: host.trim_matches(['[', ']']).to_string(), port, base: un(base), tls: None, root: String::new() };
    for (k, v) in query.split('&').filter_map(|p| p.split_once('=')) {
        match k {
            "sslmode" => a.tls = match v { "disable" => Some(false), "require" | "verify-ca" | "verify-full" => Some(true), _ => None },
            "sslrootcert" => a.root = un(v),
            _ => {}
        }
    }
    if a.host.is_empty() || a.user.is_empty() {
        return Err("it needs a name and a place, like: postgres://sam:secret@localhost/shop".into());
    }
    if a.base.is_empty() {
        a.base = a.user.clone();
    }
    Ok(a)
}
fn pg_b64(d: &[u8]) -> String { b64(d).replace(['\r', '\n'], "") }
fn pg_unb64(t: &str) -> Vec<u8> {
    let (mut out, mut have, mut n) = (Vec::new(), 0u32, 0);
    for c in t.bytes() {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => continue };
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
// the password never travels: both sides prove they know it (SCRAM-SHA-256).  Gives what to send, and what the server has to answer
fn pg_scram(pass: &str, bare: &str, server: &str) -> Result<(String, String), String> {
    let part = |k: &str| server.split(',').find_map(|p| p.strip_prefix(k)).unwrap_or("").to_string();
    let (nonce, salt, times) = (part("r="), pg_unb64(&part("s=")), part("i=").parse::<u32>().unwrap_or(0));
    let mine = bare.split("r=").nth(1).unwrap_or("");
    if mine.is_empty() || !nonce.starts_with(mine) || nonce.len() <= mine.len() || salt.is_empty() || !(1..=5_000_000).contains(&times) {
        return Err("its answer about the password makes no sense".into());
    }
    let key = hmac_key(pass.as_bytes());
    let mut first = salt.clone();
    first.extend([0, 0, 0, 1]);
    let mut u = hmac(&key, &first);
    let mut salted = u;
    for _ in 1..times {
        u = hmac(&key, &u);
        for (a, b) in salted.iter_mut().zip(&u) {
            *a ^= b;
        }
    }
    let sk = hmac_key(&salted);
    let client = hmac(&sk, b"Client Key");
    let stored = sha_from(sha_start().h, 0, &client);
    let end = format!("c=biws,r={}", nonce);
    let all = format!("{},{},{}", bare, server, end);
    let mark = hmac(&hmac_key(&stored), all.as_bytes());
    let proof: Vec<u8> = client.iter().zip(&mark).map(|(a, b)| a ^ b).collect();
    let theirs = hmac(&hmac_key(&hmac(&sk, b"Server Key")), all.as_bytes());
    Ok((format!("{},p={}", end, pg_b64(&proof)), format!("v={}", pg_b64(&theirs))))
}
fn pg_problem(m: &[u8]) -> String {
    let mut said = String::new();
    for f in m.split(|b| *b == 0) {
        match f.first() {
            Some(b'M') => said = String::from_utf8_lossy(&f[1..]).into_owned(),
            Some(b'D') => said = format!("{} ({})", said, String::from_utf8_lossy(&f[1..])),
            _ => {}
        }
    }
    said.trim_end_matches('.').to_string()
}
impl Pg {
    fn open(at: PgAt) -> Result<Pg, String> {
        use std::net::ToSocketAddrs;
        let gone = |e: std::io::Error| format!("I can't reach {} on port {} ({})", at.host, at.port, e);
        let all: Vec<_> = (at.host.as_str(), at.port).to_socket_addrs().map_err(gone)?.collect();
        let mut s = Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no address"));
        for a in all {
            s = std::net::TcpStream::connect_timeout(&a, std::time::Duration::from_secs(10));
            if s.is_ok() {
                break;
            }
        }
        let mut s = s.map_err(gone)?;
        let _ = s.set_nodelay(true);
        let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(300)));
        let here = matches!(at.host.as_str(), "localhost" | "127.0.0.1" | "::1");
        // another computer: only ever over a private line, unless you turn that off yourself
        let private = at.tls.unwrap_or(!here);
        let line: Box<dyn Line> = if private {
            let mut yes = [0u8];
            s.write_all(&[0, 0, 0, 8, 4, 210, 22, 47]).and_then(|_| std::io::Read::read_exact(&mut s, &mut yes)).map_err(gone)?;
            if yes[0] != b'S' {
                return Err(format!("{} doesn't offer a private line (TLS), so your password and data could be read on the way. Turn TLS on there, or on a network you trust write ?sslmode=disable at the end", at.host));
            }
            Box::new(tls::wrap(&at.host, s, &at.root).map_err(|e| format!("I don't trust the line to {}: {}", at.host, e))?)
        } else {
            Box::new(s)
        };
        let mut p = Pg { s: line, at, broken: false };
        let mut b = 196608u32.to_be_bytes().to_vec();
        for (k, v) in [("user", p.at.user.as_str()), ("database", p.at.base.as_str()), ("client_encoding", "UTF8"), ("application_name", "lakerek"), ("DateStyle", "ISO")] {
            b.extend(k.bytes().chain([0]).chain(v.replace('\0', "").bytes()).chain([0]));
        }
        b.push(0);
        let mut m = (b.len() as u32 + 4).to_be_bytes().to_vec();
        m.extend(b);
        p.send(&m)?;
        let (mut bare, mut proof) = (String::new(), String::new());
        loop {
            let (k, m) = p.next()?;
            let code = || m.get(..4).map_or(99, |x| u32::from_be_bytes(x.try_into().unwrap()));
            match k {
                b'E' => return Err(pg_problem(&m)),
                b'Z' => return Ok(p),
                b'R' => match code() {
                    0 if !bare.is_empty() && proof != "ok" => return Err("the server didn't prove it knows your password, so it may not be the real one".into()),
                    0 => {}
                    3 if private || here => {
                        let mut t = p.at.pass.replace('\0', "").into_bytes();
                        t.push(0);
                        p.tell(b'p', &t)?;
                    }
                    10 if m[4..].split(|b| *b == 0).any(|x| x == b"SCRAM-SHA-256") => {
                        bare = format!("n=,r={}", secret(24.0, 0));
                        let first = format!("n,,{}", bare);
                        let mut t = b"SCRAM-SHA-256\0".to_vec();
                        t.extend((first.len() as u32).to_be_bytes());
                        t.extend(first.bytes());
                        p.tell(b'p', &t)?;
                    }
                    11 if !bare.is_empty() => {
                        let (say, back) = pg_scram(&p.at.pass, &bare, &String::from_utf8_lossy(&m[4..]))?;
                        proof = back;
                        p.tell(b'p', say.as_bytes())?;
                    }
                    12 => if same_bytes(proof.as_bytes(), &m[4..]) { proof = "ok".into() } else { return Err("the server doesn't know your password, so it may not be the real one".into()) },
                    5 => return Err("it asks for the password in an old way (MD5) that isn't safe any more. In PostgreSQL:  set password_encryption = 'scram-sha-256', then give the user a new password".into()),
                    _ => return Err("it asks for the password in a way I don't know. Use scram-sha-256".into()),
                },
                _ => {}
            }
        }
    }
    fn send(&mut self, m: &[u8]) -> Result<(), String> {
        self.s.write_all(m).and_then(|_| self.s.flush()).map_err(|e| { self.broken = true; format!("the line to the database broke ({})", e) })
    }
    fn tell(&mut self, kind: u8, m: &[u8]) -> Result<(), String> { let b = Pg::msg(kind, m); self.send(&b) }
    fn msg(kind: u8, m: &[u8]) -> Vec<u8> {
        let mut b = vec![kind];
        b.extend((m.len() as u32 + 4).to_be_bytes());
        b.extend(m);
        b
    }
    fn next(&mut self) -> Result<(u8, Vec<u8>), String> {
        let mut h = [0u8; 5];
        let r = std::io::Read::read_exact(&mut self.s, &mut h).and_then(|_| {
            let n = u32::from_be_bytes([h[1], h[2], h[3], h[4]]) as usize;
            if !(4..1 << 30).contains(&n) {
                return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "a message I don't understand"));
            }
            let mut m = vec![0u8; n - 4];
            std::io::Read::read_exact(&mut self.s, &mut m).map(|_| m)
        });
        r.map(|m| (h[0], m)).map_err(|e| { self.broken = true; format!("the line to the database broke ({})", e) })
    }
    // one line of SQL. The values travel apart from it, so text can never become SQL
    fn go(&mut self, sql: &str, args: &[DbArg]) -> Result<PgSaid, String> {
        let mut out = Pg::msg(b'P', &[b"\0", sql.replace('\0', "").as_bytes(), b"\0\0\0"].concat());
        let mut b = vec![0, 0, 0, 0];
        b.extend((args.len() as u16).to_be_bytes());
        for a in args {
            let t = match a { DbArg::N(x) => format!("{}", x), DbArg::T(t) => t.replace('\0', "") };
            b.extend((t.len() as u32).to_be_bytes());
            b.extend(t.bytes());
        }
        b.extend([0, 0]);
        out.extend(Pg::msg(b'B', &b));
        out.extend(Pg::msg(b'D', b"P\0"));
        out.extend(Pg::msg(b'E', b"\0\0\0\0\0"));
        out.extend(Pg::msg(b'S', b""));
        self.send(&out)?;
        let (mut said, mut names, mut bad): (PgSaid, Vec<(String, u32)>, Option<String>) = (PgSaid { rows: Vec::new(), changed: 0.0 }, Vec::new(), None);
        loop {
            let (k, m) = self.next()?;
            match k {
                b'T' => {
                    let mut at = 2;
                    while at < m.len() {
                        let z = at + m[at..].iter().position(|b| *b == 0).unwrap_or(0);
                        let oid = m.get(z + 7..z + 11).map_or(0, |x| u32::from_be_bytes(x.try_into().unwrap()));
                        names.push((String::from_utf8_lossy(&m[at..z]).into_owned(), oid));
                        at = z + 19;
                    }
                }
                b'D' => {
                    let (mut at, mut row) = (2, Vec::with_capacity(names.len()));
                    for (n, oid) in &names {
                        let len = i32::from_be_bytes(m.get(at..at + 4).ok_or("a row I can't read")?.try_into().unwrap());
                        at += 4;
                        if len < 0 {
                            row.push((n.clone(), J::Null));
                            continue;
                        }
                        let t = String::from_utf8_lossy(m.get(at..at + len as usize).ok_or("a row I can't read")?).into_owned();
                        at += len as usize;
                        row.push((n.clone(), match oid {
                            16 => J::Num((t == "t") as i32 as f64),
                            20 | 21 | 23 | 26 | 700 | 701 | 1700 => t.parse().map(J::Num).unwrap_or(J::Str(t)),
                            _ => J::Str(t),
                        }));
                    }
                    said.rows.push(row);
                }
                b'C' => said.changed = String::from_utf8_lossy(&m).trim_end_matches('\0').rsplit(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0.0),
                b'E' => bad = Some(pg_problem(&m)),
                b'G' | b'H' | b'W' => bad = Some("COPY doesn't work here".into()),
                b'Z' => return bad.map_or(Ok(said), Err),
                _ => {}
            }
        }
    }
}
// where total > ?   ->   where total > $1.    A ? inside quotes stays, and ?? is a real one
fn pg_marks(sql: &str) -> (String, usize) {
    let (mut out, mut n, mut q) = (String::with_capacity(sql.len() + 8), 0, None);
    let mut it = sql.chars().peekable();
    while let Some(c) = it.next() {
        match (q, c) {
            (Some(x), c) if c == x => q = None,
            (None, '\'' | '"') => q = Some(c),
            (None, '?') if it.peek() == Some(&'?') => { it.next(); }
            (None, '?') => {
                n += 1;
                out.push_str(&format!("${}", n));
                continue;
            }
            _ => {}
        }
        out.push(c);
    }
    (out, n)
}
