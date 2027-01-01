// ---- a private line to a database somewhere else. Windows and OpenSSL do the secret part, and check who answers ----
trait Line: std::io::Read + std::io::Write + Send {}
impl<T: std::io::Read + std::io::Write + Send> Line for T {}

#[cfg(windows)]
mod tls {
    use std::ffi::c_void;
    use std::io::{Read, Write};
    type P = *mut c_void;
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Hand { a: usize, b: usize }
    #[repr(C)]
    struct Buf { size: u32, kind: u32, at: P }
    #[repr(C)]
    struct Bufs { version: u32, count: u32, all: *mut Buf }
    #[repr(C)]
    struct Cred { version: u32, n: u32, certs: P, root: P, mappers: u32, map: P, algs: u32, alg: P, protocols: u32, least: u32, most: u32, life: u32, flags: u32, format: u32 }
    #[repr(C)]
    #[derive(Default)]
    struct Sizes { head: u32, tail: u32, most: u32, buffers: u32, block: u32 }
    #[link(name = "secur32")]
    extern "system" {
        fn AcquireCredentialsHandleW(who: *const u16, package: *const u16, usage: u32, id: P, data: P, key: P, arg: P, cred: *mut Hand, until: *mut i64) -> i32;
        fn InitializeSecurityContextW(cred: *mut Hand, had: *mut Hand, name: *const u16, want: u32, r1: u32, rep: u32, input: *mut Bufs, r2: u32, new: *mut Hand, out: *mut Bufs, got: *mut u32, until: *mut i64) -> i32;
        fn QueryContextAttributesW(ctx: *mut Hand, what: u32, to: P) -> i32;
        fn EncryptMessage(ctx: *mut Hand, q: u32, b: *mut Bufs, n: u32) -> i32;
        fn DecryptMessage(ctx: *mut Hand, b: *mut Bufs, n: u32, q: *mut u32) -> i32;
        fn FreeContextBuffer(p: P) -> i32;
        fn DeleteSecurityContext(c: *mut Hand) -> i32;
        fn FreeCredentialsHandle(c: *mut Hand) -> i32;
    }
    // a company's own certificates (Amazon and Azure databases have them) come as a file:  sslrootcert=amazon.pem
    #[repr(C)]
    struct Engine { size: u32, root: P, trust: P, other: P, n: u32, more: P, flags: u32, wait: u32, most: u32, cycle: u32, only: P, people: P, only_flags: u32 }
    #[repr(C)]
    struct Want { size: usize, kind: usize, n: usize, uses: *const *const u8 } // four small numbers, each with 8 bytes of room
    #[repr(C)]
    struct Cert { kind: u32, at: P, len: u32, info: P, store: P }
    #[repr(C)]
    struct Rule { size: u32, flags: u32, extra: P }
    #[repr(C)]
    struct ForName { size: u32, side: u32, skip: u32, name: *const u16 }
    #[repr(C)]
    struct Found { size: u32, error: u32, chain: i32, element: i32, extra: P }
    #[link(name = "crypt32")]
    extern "system" {
        fn CertOpenStore(kind: usize, enc: u32, prov: usize, flags: u32, extra: P) -> P;
        fn CertAddEncodedCertificateToStore(store: P, enc: u32, at: *const u8, len: u32, how: u32, out: P) -> i32;
        fn CertCloseStore(store: P, flags: u32) -> i32;
        fn CertCreateCertificateChainEngine(c: *mut Engine, out: *mut P) -> i32;
        fn CertFreeCertificateChainEngine(e: P);
        fn CertGetCertificateChain(e: P, cert: *mut Cert, time: P, more: P, want: *mut Want, flags: u32, r: P, out: *mut P) -> i32;
        fn CertFreeCertificateChain(c: P);
        fn CertVerifyCertificateChainPolicy(rule: usize, chain: P, p: *mut Rule, s: *mut Found) -> i32;
        fn CertFreeCertificateContext(c: *mut Cert) -> i32;
    }
    // the certificates in a file:  -----BEGIN CERTIFICATE----- ... -----END CERTIFICATE-----
    fn certs(text: &str) -> Vec<Vec<u8>> {
        text.split("-----BEGIN CERTIFICATE-----").skip(1).filter_map(|p| p.split("-----END").next()).map(|p| {
            let (mut out, mut have, mut n) = (Vec::new(), 0u32, 0);
            for c in p.bytes() {
                let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => continue };
                have = (have << 6 | v as u32) & 0xffffff;
                n += 6;
                if n >= 8 { n -= 8; out.push((have >> n) as u8); }
            }
            out
        }).collect()
    }
    // is the one that answers signed by a certificate in that file, for this name, and still good?
    fn trusted(ctx: &mut Hand, name: &[u16], root: &[Vec<u8>]) -> Result<(), String> {
        unsafe {
            let null: P = std::ptr::null_mut();
            let mut cert: *mut Cert = std::ptr::null_mut();
            let r = QueryContextAttributesW(ctx, 0x53, &mut cert as *mut *mut Cert as P);
            if r != 0 || cert.is_null() { return Err(why(r)); }
            let store = CertOpenStore(2, 0, 0, 0, null);
            for c in root { CertAddEncodedCertificateToStore(store, 1, c.as_ptr(), c.len() as u32, 4, null); }
            let mut e = Engine { size: std::mem::size_of::<Engine>() as u32, root: null, trust: null, other: null, n: 0, more: null, flags: 0, wait: 0, most: 0, cycle: 0, only: store, people: null, only_flags: 0 };
            let (mut engine, mut chain) = (null, null);
            let use_for = [b"1.3.6.1.5.5.7.3.1\0".as_ptr()];
            let mut want = Want { size: std::mem::size_of::<Want>(), kind: 0, n: 1, uses: use_for.as_ptr() };
            let mut found = Found { size: std::mem::size_of::<Found>() as u32, error: 1, chain: 0, element: 0, extra: null };
            if CertCreateCertificateChainEngine(&mut e, &mut engine) != 0 {
                if CertGetCertificateChain(engine, cert, null, (*cert).store, &mut want, 0, null, &mut chain) != 0 {
                    let mut n = ForName { size: std::mem::size_of::<ForName>() as u32, side: 2, skip: 0, name: name.as_ptr() };
                    let mut rule = Rule { size: std::mem::size_of::<Rule>() as u32, flags: 0, extra: &mut n as *mut ForName as P };
                    if CertVerifyCertificateChainPolicy(4, chain, &mut rule, &mut found) == 0 { found.error = 1; }
                    CertFreeCertificateChain(chain);
                }
                CertFreeCertificateChainEngine(engine);
            }
            CertCloseStore(store, 0);
            CertFreeCertificateContext(cert);
            match found.error {
                0 => Ok(()),
                0x800B0109 | 0x800B010A => Err("its certificate isn't signed by the one in the sslrootcert file".into()),
                0x800B010F => Err("its certificate is for another name".into()),
                0x800B0101 => Err("its certificate is too old".into()),
                e => Err(format!("Windows doesn't trust its certificate ({:08x})", e)),
            }
        }
    }
    pub struct Tls { s: std::net::TcpStream, cred: Hand, ctx: Hand, sizes: Sizes, raw: Vec<u8>, ready: Vec<u8>, over: bool }
    unsafe impl Send for Tls {}
    impl Drop for Tls {
        fn drop(&mut self) {
            unsafe {
                DeleteSecurityContext(&mut self.ctx);
                FreeCredentialsHandle(&mut self.cred);
            }
        }
    }
    fn why(code: i32) -> String {
        match code as u32 {
            0x80090325 => "its certificate comes from someone this computer doesn't know".into(),
            0x80090322 => "its certificate is for another name".into(),
            0x80090328 => "its certificate is too old".into(),
            0x80090331 | 0x80090326 => "the two sides couldn't agree on how to keep it private".into(),
            c => format!("Windows says {:08x}", c),
        }
    }
    pub fn wrap(host: &str, mut s: std::net::TcpStream, root: &str) -> Result<Tls, String> {
        let own = if root.is_empty() { Vec::new() } else {
            let v = certs(&std::fs::read_to_string(root).map_err(|_| format!("I can't read the certificate file {}", root))?);
            if v.is_empty() { return Err(format!("{} has no certificate in it", root)); }
            v
        };
        let wide = |t: &str| t.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let (package, name) = (wide("Microsoft Unified Security Protocol Provider"), wide(host));
        // TLS 1.2 and up, strong ciphers only, and Windows checks the certificate and its name
        let mut c = Cred { version: 4, n: 0, certs: std::ptr::null_mut(), root: std::ptr::null_mut(), mappers: 0, map: std::ptr::null_mut(), algs: 0, alg: std::ptr::null_mut(), protocols: 0x800, least: 0, most: 0, life: 0, flags: if own.is_empty() { 0x20 } else { 0x8 } | 0x10 | 0x40_0000, format: 0 };
        let (mut cred, mut ctx, mut until, mut got) = (Hand { a: 0, b: 0 }, Hand { a: 0, b: 0 }, 0i64, 0u32);
        let null: P = std::ptr::null_mut();
        let r = unsafe { AcquireCredentialsHandleW(std::ptr::null(), package.as_ptr(), 2, null, &mut c as *mut Cred as P, null, null, &mut cred, &mut until) };
        if r != 0 {
            return Err(why(r));
        }
        let (mut raw, mut first): (Vec<u8>, bool) = (Vec::new(), true);
        let done = loop {
            let mut ins = [Buf { size: raw.len() as u32, kind: 2, at: raw.as_mut_ptr() as P }, Buf { size: 0, kind: 0, at: null }];
            let mut input = Bufs { version: 0, count: 2, all: ins.as_mut_ptr() };
            let mut outs = [Buf { size: 0, kind: 2, at: null }];
            let mut out = Bufs { version: 0, count: 1, all: outs.as_mut_ptr() };
            let had: *mut Hand = if first { std::ptr::null_mut() } else { &mut ctx };
            let mut new = ctx;
            let r = unsafe { InitializeSecurityContextW(&mut cred, had, name.as_ptr(), 0x4 | 0x8 | 0x10 | 0x100 | 0x8000 | if own.is_empty() { 0 } else { 0x80000 }, 0, 0, if first { std::ptr::null_mut() } else { &mut input }, 0, &mut new, &mut out, &mut got, &mut until) };
            if r as u32 != 0x80090318 {
                ctx = new;
            }
            if !outs[0].at.is_null() {
                let say = unsafe { std::slice::from_raw_parts(outs[0].at as *const u8, outs[0].size as usize) }.to_vec();
                unsafe { FreeContextBuffer(outs[0].at) };
                if s.write_all(&say).is_err() {
                    break Err("the line broke".to_string());
                }
            }
            match r as u32 {
                0 | 0x90312 => {
                    let left = if !first && ins[1].kind == 5 { ins[1].size as usize } else { 0 };
                    raw.drain(..raw.len() - left);
                    if r == 0 {
                        break Ok(());
                    }
                    first = false;
                    if left > 0 {
                        continue;
                    }
                }
                0x80090318 => {} // it needs the rest of the message
                _ => break Err(why(r)),
            }
            let mut b = [0u8; 16384];
            match s.read(&mut b) {
                Ok(n) if n > 0 => raw.extend(&b[..n]),
                _ => break Err("it hung up".to_string()),
            }
        };
        let mut t = Tls { s, cred, ctx, sizes: Sizes::default(), raw, ready: Vec::new(), over: false };
        done?;
        if !own.is_empty() {
            trusted(&mut t.ctx, &name, &own)?;
        }
        let r = unsafe { QueryContextAttributesW(&mut t.ctx, 4, &mut t.sizes as *mut Sizes as P) };
        if r != 0 { Err(why(r)) } else { Ok(t) }
    }
    impl Read for Tls {
        fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
            while self.ready.is_empty() && !self.over {
                if !self.raw.is_empty() {
                    let null: P = std::ptr::null_mut();
                    let mut b = [Buf { size: self.raw.len() as u32, kind: 1, at: self.raw.as_mut_ptr() as P }, Buf { size: 0, kind: 0, at: null }, Buf { size: 0, kind: 0, at: null }, Buf { size: 0, kind: 0, at: null }];
                    let mut all = Bufs { version: 0, count: 4, all: b.as_mut_ptr() };
                    let r = unsafe { DecryptMessage(&mut self.ctx, &mut all, 0, std::ptr::null_mut()) } as u32;
                    if r == 0 {
                        if let Some(d) = b.iter().find(|x| x.kind == 1) {
                            self.ready.extend(unsafe { std::slice::from_raw_parts(d.at as *const u8, d.size as usize) });
                        }
                        let left = b.iter().find(|x| x.kind == 5).map_or(0, |x| x.size as usize);
                        self.raw.drain(..self.raw.len() - left);
                        continue;
                    }
                    if r == 0x90317 {
                        self.over = true;
                        break;
                    }
                    if r != 0x80090318 {
                        return Err(std::io::Error::new(std::io::ErrorKind::Other, why(r as i32)));
                    }
                }
                let mut b = [0u8; 16384];
                let n = self.s.read(&mut b)?;
                if n == 0 {
                    self.over = true;
                }
                self.raw.extend(&b[..n]);
            }
            let n = to.len().min(self.ready.len());
            to[..n].copy_from_slice(&self.ready[..n]);
            self.ready.drain(..n);
            Ok(n)
        }
    }
    impl Write for Tls {
        fn write(&mut self, d: &[u8]) -> std::io::Result<usize> {
            for part in d.chunks(self.sizes.most.max(1) as usize) {
                let (h, t) = (self.sizes.head as usize, self.sizes.tail as usize);
                let mut m = vec![0u8; h + part.len() + t];
                m[h..h + part.len()].copy_from_slice(part);
                let at = m.as_mut_ptr();
                let mut b = unsafe { [Buf { size: h as u32, kind: 7, at: at as P }, Buf { size: part.len() as u32, kind: 1, at: at.add(h) as P }, Buf { size: t as u32, kind: 6, at: at.add(h + part.len()) as P }, Buf { size: 0, kind: 0, at: std::ptr::null_mut() }] };
                let mut all = Bufs { version: 0, count: 4, all: b.as_mut_ptr() };
                let r = unsafe { EncryptMessage(&mut self.ctx, 0, &mut all, 0) };
                if r != 0 {
                    return Err(std::io::Error::new(std::io::ErrorKind::Other, why(r)));
                }
                let n = (b[0].size + b[1].size + b[2].size) as usize;
                self.s.write_all(&m[..n])?;
            }
            Ok(d.len())
        }
        fn flush(&mut self) -> std::io::Result<()> { self.s.flush() }
    }
}

#[cfg(unix)]
mod tls {
    use std::ffi::{c_char, c_long, c_void, CString};
    use std::os::fd::AsRawFd;
    type P = *mut c_void;
    extern "C" {
        fn dlopen(n: *const c_char, f: i32) -> P;
        fn dlsym(m: P, n: *const c_char) -> P;
    }
    fn lib() -> P {
        static L: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        *L.get_or_init(|| {
            for n in ["libssl.so.3", "libssl.so.1.1", "libssl.so", "/opt/homebrew/opt/openssl/lib/libssl.dylib", "/usr/local/opt/openssl/lib/libssl.dylib", "libssl.3.dylib"] {
                let m = unsafe { dlopen(CString::new(n).unwrap().as_ptr(), 2) };
                if !m.is_null() {
                    return m as usize;
                }
            }
            0
        }) as P
    }
    macro_rules! ssl {
        ($name:literal, fn($($t:ty),*) $(-> $r:ty)?) => {{
            let p = unsafe { dlsym(lib(), concat!($name, "\0").as_ptr() as *const c_char) };
            if p.is_null() { return Err(format!("OpenSSL on this computer has no {}", $name)); }
            unsafe { std::mem::transmute::<P, extern "C" fn($($t),*) $(-> $r)?>(p) }
        }};
    }
    pub struct Tls { _s: std::net::TcpStream, ssl: P, ctx: P, read: extern "C" fn(P, *mut u8, i32) -> i32, write: extern "C" fn(P, *const u8, i32) -> i32, free: extern "C" fn(P), end: extern "C" fn(P) }
    unsafe impl Send for Tls {}
    impl Drop for Tls {
        fn drop(&mut self) {
            (self.free)(self.ssl);
            (self.end)(self.ctx);
        }
    }
    pub fn wrap(host: &str, s: std::net::TcpStream, root: &str) -> Result<Tls, String> {
        if lib().is_null() {
            return Err("I can't find OpenSSL on this computer. On Linux:  sudo apt install libssl3 ca-certificates".into());
        }
        let ctx = ssl!("SSL_CTX_new", fn(P) -> P)(ssl!("TLS_client_method", fn() -> P)());
        if ctx.is_null() {
            return Err("OpenSSL couldn't start".into());
        }
        let free = ssl!("SSL_free", fn(P));
        let end = ssl!("SSL_CTX_free", fn(P));
        ssl!("SSL_CTX_ctrl", fn(P, i32, c_long, P) -> c_long)(ctx, 123, 0x303, std::ptr::null_mut()); // TLS 1.2 and up
        if root.is_empty() {
            ssl!("SSL_CTX_set_default_verify_paths", fn(P) -> i32)(ctx);
        } else {
            let r = CString::new(root).map_err(|e| e.to_string())?;
            if ssl!("SSL_CTX_load_verify_locations", fn(P, *const c_char, *const c_char) -> i32)(ctx, r.as_ptr(), std::ptr::null()) != 1 {
                end(ctx);
                return Err(format!("I can't read the certificate \"{}\"", root));
            }
        }
        ssl!("SSL_CTX_set_verify", fn(P, i32, P))(ctx, 1, std::ptr::null_mut());
        let ssl = ssl!("SSL_new", fn(P) -> P)(ctx);
        let t = Tls { ssl, ctx, read: ssl!("SSL_read", fn(P, *mut u8, i32) -> i32), write: ssl!("SSL_write", fn(P, *const u8, i32) -> i32), free, end, _s: s };
        let name = CString::new(host).map_err(|e| e.to_string())?;
        ssl!("SSL_ctrl", fn(P, i32, c_long, *const c_char) -> c_long)(ssl, 55, 0, name.as_ptr());
        if ssl!("SSL_set1_host", fn(P, *const c_char) -> i32)(ssl, name.as_ptr()) != 1 {
            return Err("that name can't be checked".into());
        }
        ssl!("SSL_set_fd", fn(P, i32) -> i32)(ssl, t._s.as_raw_fd());
        if ssl!("SSL_connect", fn(P) -> i32)(ssl) != 1 {
            let bad = ssl!("SSL_get_verify_result", fn(P) -> c_long)(ssl);
            return Err(match bad {
                0 => "the two sides couldn't agree on how to keep it private".to_string(),
                62 => "its certificate is for another name".into(),
                10 => "its certificate is too old".into(),
                18..=21 => "its certificate comes from someone this computer doesn't know".into(),
                n => format!("its certificate isn't good (OpenSSL says {})", n),
            });
        }
        Ok(t)
    }
    impl std::io::Read for Tls {
        fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
            Ok((self.read)(self.ssl, to.as_mut_ptr(), to.len().min(1 << 30) as i32).max(0) as usize)
        }
    }
    impl std::io::Write for Tls {
        fn write(&mut self, d: &[u8]) -> std::io::Result<usize> {
            if d.is_empty() {
                return Ok(0);
            }
            let n = (self.write)(self.ssl, d.as_ptr(), d.len().min(1 << 30) as i32);
            if n <= 0 { Err(std::io::Error::new(std::io::ErrorKind::BrokenPipe, "the line broke")) } else { Ok(n as usize) }
        }
        fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
    }
}
