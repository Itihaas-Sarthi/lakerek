// Packages with a fixed version. packages/lock.txt says exactly which copy of each one this program was made with,
// so another computer, or the same one next year, gets the same code or a clear message:
//   name | where from | version | a fingerprint of its files
use crate::*;

#[derive(Clone)]
pub struct Lock {
    pub name: String,
    pub from: String,
    pub version: String, // a tag, then the exact commit, or "folder"
    pub print: String,
}
fn path(dir: &Path) -> PathBuf {
    dir.join("lock.txt")
}
pub fn read(dir: &Path) -> Vec<Lock> {
    std::fs::read_to_string(path(dir)).unwrap_or_default().lines().filter(|l| !l.trim_start().starts_with('#')).filter_map(|l| {
        let p: Vec<&str> = l.split('|').map(|x| x.trim()).collect();
        (p.len() == 4).then(|| Lock { name: p[0].into(), from: p[1].into(), version: p[2].into(), print: p[3].into() })
    }).collect()
}
pub fn write(dir: &Path, all: &[Lock]) -> Result<(), String> {
    let mut all = all.to_vec();
    all.sort_by(|a, b| a.name.cmp(&b.name));
    let rows: String = all.iter().map(|l| format!("{} | {} | {} | {}\n", l.name, l.from, l.version, l.print)).collect();
    std::fs::write(path(dir), format!("# The exact copy of each package. Keep this file with your program, and let  lakerek get  write it.\n{}", rows)).map_err(|e| format!("I couldn't write packages/lock.txt: {}", e))
}
// one line for everything in a folder: names and what's inside, in the same order on every computer
pub fn fingerprint(dir: &Path) -> std::io::Result<String> {
    fn go(top: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) -> std::io::Result<()> {
        for e in std::fs::read_dir(dir)? {
            let p = e?.path();
            if p.file_name().map_or(false, |n| n == ".git") {
                continue;
            }
            if p.is_dir() {
                go(top, &p, out)?;
            } else {
                out.push((p.strip_prefix(top).unwrap_or(&p).to_string_lossy().replace('\\', "/"), std::fs::read(&p)?));
            }
        }
        Ok(())
    }
    let mut all = Vec::new();
    go(dir, dir, &mut all)?;
    all.sort();
    let mut text = Vec::new();
    for (n, b) in all {
        text.extend(format!("{}\0{}\0", n, b.len()).bytes());
        text.extend(b);
    }
    Ok(sha256(&text).iter().map(|b| format!("{:02x}", b)).collect())
}
// https://github.com/someone/maths@v1.2   ->   the link, and the version
pub fn split_version(w: &str) -> (String, Option<String>) {
    match w.rfind('@').filter(|i| *i > w.rfind(['/', '\\']).unwrap_or(0) && *i > 0) {
        Some(i) if i + 1 < w.len() => (w[..i].to_string(), Some(w[i + 1..].to_string())),
        _ => (w.to_string(), None),
    }
}
fn git(at: Option<&Path>, args: &[&str]) -> Result<std::process::Output, String> {
    let mut c = Command::new("git");
    if let Some(d) = at {
        c.arg("-C").arg(d);
    }
    // the same letters on Windows and Linux, and no questions
    c.args(["-c", "core.autocrlf=false", "-c", "advice.detachedHead=false"]).args(args).env("GIT_TERMINAL_PROMPT", "0").output().map_err(|_| "Getting a package from the internet needs git.\nWhat to do: install it from git-scm.com, then try again.".to_string())
}
// gets a link at a tag or commit, and says which commit it was
pub fn clone(from: &str, version: Option<&str>, dest: &Path) -> Result<Option<String>, String> {
    let commit = version.map_or(false, |v| v.len() == 40 && v.bytes().all(|b| b.is_ascii_hexdigit()));
    let to = dest.to_string_lossy().to_string();
    let mut args = vec!["clone", "--quiet"];
    if !commit {
        args.extend(["--depth", "1"]);
        if let Some(v) = version {
            args.extend(["--branch", v]);
        }
    }
    args.extend(["--", from, &to]);
    let o = git(None, &args)?;
    if !o.status.success() {
        println!("I couldn't get {}{}: {}", from, version.map_or(String::new(), |v| format!(" at {}", v)), String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("").trim());
        return Ok(None);
    }
    if commit && !git(Some(dest), &["checkout", "--quiet", version.unwrap()])?.status.success() {
        println!("{} doesn't have the version {} any more.", from, version.unwrap());
        return Ok(None);
    }
    Ok(Some(String::from_utf8_lossy(&git(Some(dest), &["rev-parse", "HEAD"])?.stdout).trim().to_string()))
}
// lakerek get check: is every package still the copy that was locked?
pub fn check() -> Result<i32, String> {
    let dir = PathBuf::from("packages");
    let all = read(&dir);
    if all.is_empty() {
        println!("No package has a fixed version yet. `lakerek get` writes them in packages/lock.txt.");
        return Ok(0);
    }
    let mut bad = 0;
    for l in &all {
        let d = dir.join(&l.name);
        let said = if !d.is_dir() { "is missing. Get it with:  lakerek get".to_string() } else if fingerprint(&d).map_err(|e| e.to_string())? != l.print { "was changed since it was locked. If that was you, lock it again with:  lakerek get lock".to_string() } else { continue };
        println!("{} {}", l.name, said);
        bad += 1;
    }
    if bad == 0 {
        println!("{} package{}, all exactly as locked.", all.len(), if all.len() == 1 { "" } else { "s" });
    }
    Ok((bad > 0) as i32)
}
// lakerek get lock: today's copies are the right ones
pub fn lock_now() -> Result<i32, String> {
    let dir = PathBuf::from("packages");
    let mut all = read(&dir);
    for e in std::fs::read_dir(&dir).map_err(|_| "There's no packages folder here.".to_string())?.flatten().filter(|e| e.path().is_dir()) {
        let name = e.file_name().to_string_lossy().to_string();
        let print = fingerprint(&e.path()).map_err(|e| e.to_string())?;
        match all.iter_mut().find(|l| l.name == name) {
            Some(l) => if l.print != print { l.print = print; l.version = "changed here".into() },
            None => all.push(Lock { name, from: "packages".into(), version: "folder".into(), print }),
        }
    }
    write(&dir, &all)?;
    println!("Locked {} package{} in packages/lock.txt.", all.len(), if all.len() == 1 { "" } else { "s" });
    Ok(0)
}
pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2];
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut m = data.to_vec();
    m.push(0x80);
    while m.len() % 64 != 56 {
        m.push(0);
    }
    m.extend((data.len() as u64 * 8).to_be_bytes());
    for c in m.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([c[i * 4], c[i * 4 + 1], c[i * 4 + 2], c[i * 4 + 3]]);
        }
        for i in 16..64 {
            let a = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let b = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(a).wrapping_add(w[i - 7]).wrapping_add(b);
        }
        let mut v = h;
        for i in 0..64 {
            let a = v[7].wrapping_add(v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25)).wrapping_add((v[4] & v[5]) ^ (!v[4] & v[6])).wrapping_add(K[i]).wrapping_add(w[i]);
            let b = (v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22)).wrapping_add((v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]));
            v = [a.wrapping_add(b), v[0], v[1], v[2], v[3].wrapping_add(a), v[4], v[5], v[6]];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    let mut out = [0; 32];
    for (i, x) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&x.to_be_bytes());
    }
    out
}
#[test]
fn sha256_is_right() {
    let hex = |b: [u8; 32]| b.iter().map(|b| format!("{:02x}", b)).collect::<String>();
    assert_eq!(hex(sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    assert_eq!(hex(sha256(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
}
