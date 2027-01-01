// ---- files, secrets, queues and AI in the clouds: Amazon (AWS) and Microsoft (Azure) ----
// Who the program is comes from where it runs, the way each cloud does it itself, so there are no keys in the program:
// settings, the files the `aws` and `az` programs make, a role on the server, a container's role, or a Kubernetes account
struct Said { code: u32, body: String }
enum Load<'a> { No, Text(&'a str), File(&'a str) }
fn cloud_code(t: &str, slash: bool) -> String {
    t.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) || (slash && b == b'/') { (b as char).to_string() } else { format!("%{:02X}", b) }).collect()
}
fn cloud_pairs(q: &[(&str, &str)]) -> String {
    let mut v: Vec<String> = q.iter().map(|(k, v)| format!("{}={}", cloud_code(k, false), cloud_code(v, false))).collect();
    v.sort();
    v.join("&")
}
// asks once more, a little later, when a cloud is busy
fn cloud_ask(how: &str, url: &str, heads: &[(String, String)], load: &Load, to: Option<&str>, secs: u32, line: usize) -> Result<Said, String> {
    let mut s = format!("url = {}\ngloboff\npath-as-is\nnoproxy = \"169.254.169.254,169.254.170.2,169.254.170.23,localhost,127.0.0.1\"\nmax-time = {}\nrequest = {}\n", curl_quote(url), secs, curl_quote(how));
    for (k, v) in heads { s.push_str(&format!("header = {}\n", curl_quote(&format!("{}: {}", k, v)))); }
    match load {
        Load::No => {}
        Load::Text(t) => s.push_str(&format!("data-raw = \"{}\"\n", t.replace('\\', "\\\\").replace('"', "\\\"").replace('\r', "\\r").replace('\n', "\\n").replace('\t', "\\t"))),
        Load::File(f) => s.push_str(&format!("upload-file = {}\n", curl_quote(f))),
    }
    if let Some(f) = to { s.push_str(&format!("output = {}\n", curl_quote(f))); }
    for t in 0..4 {
        let (ok, text, why) = curl_with(&s, &["--proto", "=http,https", "-A", "Lakerek", "-w", "\n%{http_code}"], line);
        if !ok {
            return Err(why.trim().splitn(2, ") ").last().unwrap_or("").to_string());
        }
        let (body, code) = text.rsplit_once('\n').unwrap_or((&text, "0"));
        let code: u32 = code.trim().parse().unwrap_or(0);
        if t < 3 && (matches!(code, 429 | 500 | 502 | 503 | 504) || code == 400 && body.contains("Throttl")) {
            std::thread::sleep(std::time::Duration::from_millis(200 << t));
            continue;
        }
        return Ok(Said { code, body: body.to_string() });
    }
    unreachable!()
}
// <Key>a.txt</Key><Key>b.txt</Key>   ->   a.txt, b.txt
fn cloud_xml(t: &str, tag: &str) -> Vec<String> {
    let (a, z) = (format!("<{}>", tag), format!("</{}>", tag));
    t.split(&a).skip(1).filter_map(|p| p.split_once(&z)).map(|p| p.0.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&#39;", "'").replace("&#xD;", "\r").replace("&amp;", "&")).collect()
}
fn cloud_no(what: &str, s: &Said, line: usize) -> ! {
    let j = jparse(&s.body);
    let said = j.as_ref().and_then(|j| ["message", "Message", "error.message", "error_description"].iter().map(|p| jdig(j, p).map_or(String::new(), |x| x.plain())).find(|t| !t.is_empty())).or_else(|| cloud_xml(&s.body, "Message").into_iter().next()).unwrap_or_else(|| s.body.chars().take(200).collect());
    let fix = match s.code {
        401 | 403 => "this program isn't allowed to do that. Give its role, or its key, the right to in the cloud's own settings.",
        404 => "check the name, and the region it's in.",
        _ => "try again in a moment, or put it inside  try ... if it fails.",
    };
    die(line, format!("{} answered with mistake {}: {}", what, s.code, said.trim()), fix)
}
fn cloud_now() -> (f64, String) {
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    let s = n as i64;
    let ((y, m, d), r) = (day_parts(s.div_euclid(86400)), s.rem_euclid(86400));
    (n, format!("{:04}{:02}{:02}T{:02}{:02}{:02}Z", y, m, d, r / 3600, r % 3600 / 60, r % 60))
}
// 2027-01-31T09:05:00Z, or seconds since 1970
fn cloud_until(t: &str) -> f64 {
    if let Ok(n) = t.trim().parse::<f64>() { return n; }
    let n: Vec<i64> = t.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse().ok()).collect();
    if n.len() < 6 { return 0.0; }
    let (y, m, d) = (n[0], n[1], n[2]);
    let (a, b) = (if m <= 2 { y - 1 } else { y }, if m > 2 { m - 3 } else { m + 9 });
    let era = a.div_euclid(400);
    let e = a - era * 400;
    ((era * 146097 + e * 365 + e / 4 - e / 100 + (153 * b + 2) / 5 + d - 1 - 719468) * 86400 + n[3] * 3600 + n[4] * 60 + n[5]) as f64
}

// ---- Amazon ----
#[derive(Clone, Default)]
struct AwsKey { id: String, secret: String, token: String, until: f64 }
static AWS_KEY: std::sync::Mutex<Option<AwsKey>> = std::sync::Mutex::new(None);
fn home_file(p: &str) -> String { format!("{}/{}", env_get(if cfg!(windows) { "USERPROFILE" } else { "HOME" }), p) }
// a value in ~/.aws/credentials or ~/.aws/config
fn aws_file(name: &str) -> String {
    let who = Some(env_get("AWS_PROFILE")).filter(|p| !p.is_empty()).unwrap_or("default".into());
    let or = |n: &str, d: &str| Some(env_get(n)).filter(|p| !p.is_empty()).unwrap_or_else(|| home_file(d));
    for f in [or("AWS_SHARED_CREDENTIALS_FILE", ".aws/credentials"), or("AWS_CONFIG_FILE", ".aws/config")] {
        let mut mine = false;
        for l in std::fs::read_to_string(f).unwrap_or_default().lines() {
            let l = l.trim();
            if l.starts_with('[') {
                mine = l.trim_matches(['[', ']']).trim().trim_start_matches("profile ").trim() == who;
            } else if let (true, Some((k, v))) = (mine, l.split_once('=')) {
                if k.trim() == name { return v.trim().to_string(); }
            }
        }
    }
    String::new()
}
fn aws_region(line: usize) -> String {
    [env_get("AWS_REGION"), env_get("AWS_DEFAULT_REGION"), aws_file("region")].into_iter().find(|r| !r.trim().is_empty()).map(|r| r.trim().to_string())
        .unwrap_or_else(|| die(line, "I don't know which part of Amazon's cloud to use.".into(), "put it in the setting AWS_REGION, like: AWS_REGION=eu-west-1"))
}
fn aws_json(t: &str) -> Option<AwsKey> {
    let j = jparse(t)?;
    let g = |n: &str| part_of::<String>(&j, &n.to_lowercase()).unwrap_or_default();
    let k = AwsKey { id: g("AccessKeyId"), secret: g("SecretAccessKey"), token: if g("Token").is_empty() { g("SessionToken") } else { g("Token") }, until: cloud_until(&g("Expiration")) };
    (!k.id.is_empty() && !k.secret.is_empty()).then_some(k)
}
fn aws_find(line: usize) -> Option<AwsKey> {
    let e = |n: &str| env_get(n).trim().to_string();
    let get = |url: &str, h: &[(String, String)], how: &str, secs| cloud_ask(how, url, h, &Load::No, None, secs, line).ok().filter(|s| s.code == 200).map(|s| s.body);
    if !e("AWS_ACCESS_KEY_ID").is_empty() {
        return Some(AwsKey { id: e("AWS_ACCESS_KEY_ID"), secret: e("AWS_SECRET_ACCESS_KEY"), token: e("AWS_SESSION_TOKEN"), until: 0.0 });
    }
    // a Kubernetes account that stands for a role
    if let (false, Ok(t)) = (e("AWS_ROLE_ARN").is_empty(), std::fs::read_to_string(e("AWS_WEB_IDENTITY_TOKEN_FILE"))) {
        let name = Some(e("AWS_ROLE_SESSION_NAME")).filter(|n| !n.is_empty()).unwrap_or("lakerek".into());
        let at = aws_at("sts", &aws_region(line));
        let body = cloud_pairs(&[("Action", "AssumeRoleWithWebIdentity"), ("Version", "2011-06-15"), ("RoleArn", &e("AWS_ROLE_ARN")), ("RoleSessionName", &name), ("WebIdentityToken", t.trim())]);
        let s = cloud_ask("POST", &format!("{}/", at), &[("Content-Type".into(), "application/x-www-form-urlencoded".into())], &Load::Text(&body), None, 20, line).ok()?;
        if s.code != 200 { cloud_no("Amazon's sign-in", &s, line) }
        let x = |t: &str| cloud_xml(&s.body, t).into_iter().next().unwrap_or_default();
        return Some(AwsKey { id: x("AccessKeyId"), secret: x("SecretAccessKey"), token: x("SessionToken"), until: cloud_until(&x("Expiration")) });
    }
    if !aws_file("aws_access_key_id").is_empty() {
        return Some(AwsKey { id: aws_file("aws_access_key_id"), secret: aws_file("aws_secret_access_key"), token: aws_file("aws_session_token"), until: 0.0 });
    }
    // a container's role
    let at = if !e("AWS_CONTAINER_CREDENTIALS_RELATIVE_URI").is_empty() { format!("http://169.254.170.2{}", e("AWS_CONTAINER_CREDENTIALS_RELATIVE_URI")) } else { e("AWS_CONTAINER_CREDENTIALS_FULL_URI") };
    if !at.is_empty() {
        let t = std::fs::read_to_string(e("AWS_CONTAINER_AUTHORIZATION_TOKEN_FILE")).unwrap_or_else(|_| e("AWS_CONTAINER_AUTHORIZATION_TOKEN"));
        let h: Vec<(String, String)> = if t.trim().is_empty() { vec![] } else { vec![("Authorization".into(), t.trim().into())] };
        return get(&at, &h, "GET", 5).and_then(|t| aws_json(&t));
    }
    // signed in on this computer with  aws login  or  aws sso login
    if std::path::Path::new(&home_file(".aws/config")).exists() {
        if let Ok(o) = std::process::Command::new("aws").args(["configure", "export-credentials", "--format", "process"]).stderr(std::process::Stdio::null()).output() {
            if let Some(k) = aws_json(&String::from_utf8_lossy(&o.stdout)) { return Some(k); }
        }
    }
    // the role of the server it runs on
    if e("AWS_EC2_METADATA_DISABLED") == "true" { return None; }
    let base = Some(e("AWS_EC2_METADATA_SERVICE_ENDPOINT")).filter(|b| !b.is_empty()).unwrap_or("http://169.254.169.254".into());
    let t = get(&format!("{}/latest/api/token", base), &[("X-aws-ec2-metadata-token-ttl-seconds".into(), "300".into())], "PUT", 2)?;
    let h = [("X-aws-ec2-metadata-token".to_string(), t.trim().to_string())];
    let role = get(&format!("{}/latest/meta-data/iam/security-credentials/", base), &h, "GET", 2)?;
    get(&format!("{}/latest/meta-data/iam/security-credentials/{}", base, role.lines().next()?.trim()), &h, "GET", 2).and_then(|t| aws_json(&t))
}
fn aws_key(line: usize) -> AwsKey {
    if let Some(k) = AWS_KEY.lock().unwrap_or_else(|e| e.into_inner()).clone().filter(|k| k.until == 0.0 || k.until > cloud_now().0 + 300.0) {
        return k;
    }
    let k = aws_find(line).unwrap_or_else(|| die(line, "I don't know who this program is on Amazon's cloud.".into(), "on your own computer:  aws login . On a server, give it a role. Or set AWS_ACCESS_KEY_ID and AWS_SECRET_ACCESS_KEY."));
    *AWS_KEY.lock().unwrap_or_else(|e| e.into_inner()) = Some(k.clone());
    k
}
// where a service is. AWS_ENDPOINT_URL is for stand-ins and other clouds that speak the same way
fn aws_at(service: &str, region: &str) -> String {
    let own = [env_get(&format!("AWS_ENDPOINT_URL_{}", service.to_uppercase().replace('-', "_"))), env_get("AWS_ENDPOINT_URL")].into_iter().find(|u| !u.is_empty());
    own.map(|u| u.trim_end_matches('/').to_string()).unwrap_or_else(|| format!("https://{}.{}.amazonaws.com{}", service, region, if region.starts_with("cn-") { ".cn" } else { "" }))
}
// signs a question the way Amazon wants it (Signature Version 4)
fn aws_sign(k: &AwsKey, service: &str, region: &str, how: &str, url: &str, heads: &[(String, String)], hash: &str, when: &str) -> Vec<(String, String)> {
    let rest = url.split_once("://").map_or(url, |x| x.1);
    let (host, path) = rest.split_once('/').map_or((rest, ""), |x| x);
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    // S3 takes the address as it is. Everyone else wants it coded once more
    let path = if service == "s3" { format!("/{}", path) } else { format!("/{}", cloud_code(path, true)) };
    let mut all: Vec<(String, String)> = heads.iter().map(|(a, b)| (a.to_lowercase(), b.trim().to_string())).collect();
    all.push(("host".into(), host.to_string()));
    all.push(("x-amz-date".into(), when.to_string()));
    if service == "s3" { all.push(("x-amz-content-sha256".into(), hash.to_string())); }
    if !k.token.is_empty() { all.push(("x-amz-security-token".into(), k.token.clone())); }
    all.sort();
    let names = all.iter().map(|h| h.0.as_str()).collect::<Vec<_>>().join(";");
    let mut q: Vec<String> = query.split('&').filter(|x| !x.is_empty()).map(|x| if x.contains('=') { x.to_string() } else { format!("{}=", x) }).collect();
    q.sort();
    let one = format!("{}\n{}\n{}\n{}\n{}\n{}", how, path, q.join("&"), all.iter().map(|h| format!("{}:{}\n", h.0, h.1)).collect::<String>(), names, hash);
    let scope = format!("{}/{}/{}/aws4_request", &when[..8], region, service);
    let two = format!("AWS4-HMAC-SHA256\n{}\n{}\n{}", when, scope, sha256(&one));
    let mut key = hmac(&hmac_key(format!("AWS4{}", k.secret).as_bytes()), when[..8].as_bytes());
    for p in [region, service, "aws4_request"] { key = hmac(&hmac_key(&key), p.as_bytes()); }
    let mark = hex_of(&hmac(&hmac_key(&key), two.as_bytes()));
    let mut out: Vec<(String, String)> = all.into_iter().filter(|h| h.0 != "host").collect();
    out.push(("Authorization".into(), format!("AWS4-HMAC-SHA256 Credential={}/{}, SignedHeaders={}, Signature={}", k.id, scope, names, mark)));
    out
}
fn aws_ask(service: &str, sign_as: &str, region: &str, how: &str, url: &str, heads: &[(String, String)], load: &Load, to: Option<&str>, line: usize) -> Said {
    let hash = match load {
        Load::No => sha256(""),
        Load::Text(t) => sha256(t),
        Load::File(f) => match std::fs::read(f) { Ok(b) => hex_of(&sha_from(sha_start().h, 0, &b)), Err(_) => die(line, format!("I can't read the file \"{}\".", f), "check its name.") },
    };
    let h = aws_sign(&aws_key(line), sign_as, region, how, url, heads, &hash, &cloud_now().1);
    cloud_ask(how, url, &h, load, to, 300, line).unwrap_or_else(|e| die(line, format!("I couldn't reach Amazon's {} ({}).", service, e), "check your internet, and the region."))
}
// the services that talk in JSON
fn aws_say(service: &str, region: &str, target: &str, kind: &str, body: &str, what: &str, line: usize) -> J {
    let h = [("Content-Type".to_string(), format!("application/x-amz-json-{}", kind)), ("X-Amz-Target".to_string(), target.to_string())];
    let s = aws_ask(service, service, region, "POST", &format!("{}/", aws_at(service, region)), &h, &Load::Text(body), None, line);
    if s.code != 200 { cloud_no(what, &s, line) }
    jparse(&s.body).unwrap_or(J::Null)
}

// ---- Microsoft ----
static AZURE_TOKENS: std::sync::Mutex<Vec<(String, String, f64)>> = std::sync::Mutex::new(Vec::new());
fn azure_token(what: &str, line: usize) -> String {
    if let Some(t) = AZURE_TOKENS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|t| t.0 == what && t.2 > cloud_now().0 + 300.0) {
        return t.1.clone();
    }
    let e = |n: &str| env_get(n).trim().to_string();
    let read = |s: Result<Said, String>, need: bool| -> Option<(String, f64)> {
        let s = s.ok()?;
        if s.code != 200 { if need { cloud_no("Azure's sign-in", &s, line) } return None; }
        let j = jparse(&s.body)?;
        let g = |n: &str| jdig(&j, n).map_or(String::new(), |x| x.plain());
        let until = if g("expires_on").is_empty() { cloud_now().0 + g("expires_in").parse::<f64>().unwrap_or(600.0) } else { cloud_until(&g("expires_on")) };
        Some((g("access_token"), until))
    };
    let (id, tenant) = (e("AZURE_CLIENT_ID"), e("AZURE_TENANT_ID"));
    let host = Some(e("AZURE_AUTHORITY_HOST")).filter(|h| !h.is_empty()).unwrap_or("https://login.microsoftonline.com".into());
    let form = |extra: &[(&str, &str)]| {
        let scope = format!("{}/.default", what);
        let mut q = vec![("client_id", id.as_str()), ("scope", scope.as_str()), ("grant_type", "client_credentials")];
        q.extend(extra);
        cloud_ask("POST", &format!("{}/{}/oauth2/v2.0/token", host.trim_end_matches('/'), cloud_code(&tenant, false)), &[("Content-Type".into(), "application/x-www-form-urlencoded".into())], &Load::Text(&cloud_pairs(&q)), None, 20, line)
    };
    let got = if let (false, Ok(t)) = (id.is_empty() || tenant.is_empty(), std::fs::read_to_string(e("AZURE_FEDERATED_TOKEN_FILE"))) {
        // a Kubernetes account that stands for an identity
        read(form(&[("client_assertion_type", "urn:ietf:params:oauth:client-assertion-type:jwt-bearer"), ("client_assertion", t.trim())]), true)
    } else if !e("AZURE_CLIENT_SECRET").is_empty() {
        read(form(&[("client_secret", &e("AZURE_CLIENT_SECRET"))]), true)
    } else if !e("IDENTITY_ENDPOINT").is_empty() {
        let mut q = vec![("resource", what), ("api-version", "2019-08-01")];
        if !id.is_empty() { q.push(("client_id", &id)); }
        read(cloud_ask("GET", &format!("{}?{}", e("IDENTITY_ENDPOINT"), cloud_pairs(&q)), &[("X-IDENTITY-HEADER".into(), e("IDENTITY_HEADER"))], &Load::No, None, 20, line), true)
    } else {
        // signed in on this computer with  az login , or the identity of the server it runs on
        let mut c = std::process::Command::new(if cfg!(windows) { "az.cmd" } else { "az" });
        let o = c.args(["account", "get-access-token", "--output", "json", "--resource", what]).stderr(std::process::Stdio::null()).output().ok();
        o.and_then(|o| jparse(&String::from_utf8_lossy(&o.stdout))).and_then(|j| Some((jdig(&j, "accessToken")?.plain(), cloud_until(&jdig(&j, "expires_on")?.plain())))).or_else(|| {
            let mut q = vec![("resource", what), ("api-version", "2018-02-01")];
            if !id.is_empty() { q.push(("client_id", &id)); }
            read(cloud_ask("GET", &format!("http://169.254.169.254/metadata/identity/oauth2/token?{}", cloud_pairs(&q)), &[("Metadata".into(), "true".into())], &Load::No, None, 2, line), false)
        })
    };
    let Some((t, until)) = got.filter(|g| !g.0.is_empty()) else { die(line, "I don't know who this program is on Azure.".into(), "on your own computer:  az login . On a server, give it a managed identity. Or set AZURE_TENANT_ID, AZURE_CLIENT_ID and AZURE_CLIENT_SECRET.") };
    let mut all = AZURE_TOKENS.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|x| x.0 != what);
    all.push((what.to_string(), t.clone(), until));
    t
}
fn from_b64(t: &str) -> Vec<u8> {
    let (mut out, mut have, mut n) = (Vec::new(), 0u32, 0);
    for c in t.bytes() {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' | b'-' => 62, b'/' | b'_' => 63, _ => continue };
        have = (have << 6 | v as u32) & 0xffffff;
        n += 6;
        if n >= 8 { n -= 8; out.push((have >> n) as u8); }
    }
    out
}
// a storage account: files (blob) and queues. AZURE_STORAGE_KEY is for one that uses its key, and everyone else signs in
fn azure_ask(kind: &str, account: &str, how: &str, path: &str, query: &[(&str, &str)], more: &[(String, String)], load: &Load, to: Option<&str>, line: usize) -> Said {
    let base = Some(env_get(&format!("AZURE_STORAGE_{}_ENDPOINT", kind.to_uppercase()))).filter(|u| !u.is_empty()).map(|u| u.trim_end_matches('/').to_string()).unwrap_or_else(|| format!("https://{}.{}.core.windows.net", account, kind));
    let path = cloud_code(path, true);
    let url = format!("{}/{}{}{}", base, path, if query.is_empty() { "" } else { "?" }, cloud_pairs(query));
    let when = {
        // Sun, 31 Jan 2027 09:05:00 GMT
        let s = cloud_now().0 as i64;
        let ((y, m, d), r) = (day_parts(s.div_euclid(86400)), s.rem_euclid(86400));
        format!("{}, {:02} {} {} {:02}:{:02}:{:02} GMT", ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][s.div_euclid(86400).rem_euclid(7) as usize], d, ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][m as usize - 1], y, r / 3600, r % 3600 / 60, r % 60)
    };
    let len = match load { Load::No => 0, Load::Text(t) => t.len(), Load::File(f) => std::fs::metadata(f).map_or_else(|_| die(line, format!("I can't read the file \"{}\".", f), "check its name."), |m| m.len() as usize) };
    let mut h: Vec<(String, String)> = more.to_vec();
    h.push(("x-ms-version".into(), "2023-11-03".into()));
    h.push(("x-ms-date".into(), when));
    let kind_of = if matches!(load, Load::No) { "" } else { "application/octet-stream" };
    if !kind_of.is_empty() { h.push(("Content-Type".into(), kind_of.into())); }
    if len == 0 && how != "GET" && how != "HEAD" && how != "DELETE" { h.push(("Content-Length".into(), "0".into())); }
    let key = env_get("AZURE_STORAGE_KEY");
    if key.is_empty() {
        h.push(("Authorization".into(), format!("Bearer {}", azure_token("https://storage.azure.com", line))));
    } else {
        let mut ms: Vec<String> = h.iter().filter(|x| x.0.to_lowercase().starts_with("x-ms-")).map(|x| format!("{}:{}\n", x.0.to_lowercase(), x.1)).collect();
        ms.sort();
        let own = base.split_once("://").and_then(|x| x.1.split_once('/')).map_or(String::new(), |x| format!("/{}", x.1));
        let mut q: Vec<String> = query.iter().map(|(k, v)| format!("\n{}:{}", k, v)).collect();
        q.sort();
        let text = format!("{}\n\n\n{}\n\n{}\n\n\n\n\n\n\n{}/{}{}/{}{}", how, if len == 0 { String::new() } else { len.to_string() }, kind_of, ms.concat(), account, own, path, q.concat());
        h.push(("Authorization".into(), format!("SharedKey {}:{}", account, b64(&hmac(&hmac_key(&from_b64(&key)), text.as_bytes())))));
    }
    cloud_ask(how, &url, &h, load, to, 300, line).unwrap_or_else(|e| die(line, format!("I couldn't reach Azure ({}).", e), "check your internet, and the name of the account."))
}

// ---- the words ----
// "s3://my-bucket/reports/july.csv"      "azure://my-account/reports/july.csv"
enum Place { S3 { bucket: String, key: String }, Azure { account: String, path: String } }
fn cloud_place(at: &str, line: usize) -> Place {
    let t = at.trim();
    if let Some((b, k)) = t.strip_prefix("s3://").map(|r| r.split_once('/').unwrap_or((r, ""))).filter(|x| !x.0.is_empty()) {
        return Place::S3 { bucket: b.into(), key: k.into() };
    }
    if let Some((a, p)) = t.strip_prefix("azure://").and_then(|r| r.split_once('/')).filter(|x| !x.0.is_empty() && !x.1.is_empty() && x.0.bytes().all(|b| b.is_ascii_alphanumeric())) {
        return Place::Azure { account: a.into(), path: p.into() };
    }
    die(line, format!("\"{}\" isn't a place in a cloud.", at), "write it like  \"s3://my-bucket/reports/july.csv\"  or  \"azure://my-account/reports/july.csv\"")
}
fn s3_url(bucket: &str, key: &str, region: &str) -> String {
    let at = aws_at("s3", region);
    // a bucket has an address of its own, unless its name has a dot in it, or it's a stand-in
    if at.contains(".amazonaws.com") && !bucket.contains('.') { format!("{}/{}", at.replacen("://", &format!("://{}.", bucket), 1), cloud_code(key, true)) } else { format!("{}/{}/{}", at, bucket, cloud_code(key, true)) }
}
fn cloud_file(how: &str, at: &str, load: &Load, to: Option<&str>, line: usize) -> String {
    let s = match cloud_place(at, line) {
        Place::S3 { bucket, key } => {
            if key.is_empty() { die(line, format!("\"{}\" is only the bucket.", at), "add the file's name, like: \"s3://my-bucket/reports/july.csv\"") }
            let r = aws_region(line);
            aws_ask("S3", "s3", &r, how, &s3_url(&bucket, &key, &r), &[], load, to, line)
        }
        Place::Azure { account, path } => {
            if !path.contains('/') { die(line, format!("\"{}\" is only the container.", at), "add the file's name, like: \"azure://my-account/reports/july.csv\"") }
            azure_ask("blob", &account, how, &path, &[], &if how == "PUT" { vec![("x-ms-blob-type".to_string(), "BlockBlob".to_string())] } else { vec![] }, load, to, line)
        }
    };
    if s.code >= 300 && !(how == "DELETE" && s.code == 404) {
        let mut s = s;
        if let Some(f) = to { s.body = std::fs::read_to_string(f).unwrap_or_default(); let _ = std::fs::remove_file(f); }
        if s.code == 404 { die(line, format!("There's no file {}.", at), "check its name.") }
        cloud_no(at, &s, line)
    }
    s.body
}
fn w_cloud_save(line: usize, at: &str, text: &str) {
    if pretended("PUT", at, text, line).is_none() { cloud_file("PUT", at, &Load::Text(text), None, line); }
}
fn w_cloud_load(line: usize, at: &str) -> String { pretended("GET", at, "", line).unwrap_or_else(|| cloud_file("GET", at, &Load::No, None, line)) }
fn w_cloud_delete(line: usize, at: &str) { if pretended("DELETE", at, "", line).is_none() { cloud_file("DELETE", at, &Load::No, None, line); } }
// any kind of file, like a picture: from this computer to the cloud, and back
fn w_cloud_put(line: usize, file: &str, at: &str) { if pretended("PUT", at, file, line).is_none() { cloud_file("PUT", at, &Load::File(file), None, line); } }
fn w_cloud_get(line: usize, at: &str, file: &str) {
    match pretended("GET", at, "", line) {
        Some(t) => { let _ = std::fs::write(file, t); }
        None => {
            // the old file stays until the new one is all there
            let part = format!("{}.part", file);
            cloud_file("GET", at, &Load::No, Some(&part), line);
            if std::fs::rename(&part, file).is_err() { die(line, format!("I can't write the file \"{}\".", file), "check the folder is there, and that nothing else has the file open.") }
        }
    }
}
// cloud_files("s3://my-bucket/reports/"):  every file that starts like that, with its whole address
fn w_cloud_files(line: usize, at: &str) -> Lst<String> {
    if let Some(t) = pretended("LIST", at, "", line) {
        return newlst(t.lines().map(|l| l.to_string()).filter(|l| !l.is_empty()).collect());
    }
    let (mut out, mut next) = (Vec::new(), String::new());
    loop {
        let s = match cloud_place(at, line) {
            Place::S3 { bucket, key } => {
                let r = aws_region(line);
                let mut q = vec![("list-type", "2"), ("prefix", key.as_str())];
                if !next.is_empty() { q.push(("continuation-token", &next)); }
                let s = aws_ask("S3", "s3", &r, "GET", &format!("{}?{}", s3_url(&bucket, "", &r), cloud_pairs(&q)), &[], &Load::No, None, line);
                out.extend(cloud_xml(&s.body, "Key").into_iter().map(|k| format!("s3://{}/{}", bucket, k)));
                next = cloud_xml(&s.body, "NextContinuationToken").into_iter().next().unwrap_or_default();
                s
            }
            Place::Azure { account, path } => {
                let (box_, start) = path.split_once('/').unwrap_or((&path, ""));
                let mut q = vec![("restype", "container"), ("comp", "list"), ("prefix", start)];
                if !next.is_empty() { q.push(("marker", &next)); }
                let s = azure_ask("blob", &account, "GET", box_, &q, &[], &Load::No, None, line);
                out.extend(s.body.split("<Blob>").skip(1).filter_map(|b| cloud_xml(b, "Name").into_iter().next()).map(|k| format!("azure://{}/{}/{}", account, box_, k)));
                next = cloud_xml(&s.body, "NextMarker").into_iter().next().unwrap_or_default();
                s
            }
        };
        if s.code != 200 { cloud_no(at, &s, line) }
        if next.is_empty() { return newlst(out); }
    }
}
// cloud_secret("aws:shop/db-password")     cloud_secret("azure:my-vault/db-password").   Kept for 5 minutes
fn w_cloud_secret(line: usize, name: &str) -> String {
    if let Some(t) = pretended("SECRET", name, "", line) { return t; }
    static HAD: std::sync::Mutex<Vec<(String, String, std::time::Instant)>> = std::sync::Mutex::new(Vec::new());
    if let Some(h) = HAD.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|h| h.0 == name && h.2.elapsed().as_secs() < 300) { return h.1.clone(); }
    let v = if let Some(n) = name.trim().strip_prefix("aws:") {
        let j = aws_say("secretsmanager", &aws_region(line), "secretsmanager.GetSecretValue", "1.1", &format!("{{\"SecretId\":{}}}", jquote(n.trim())), "Amazon's Secrets Manager", line);
        jdig(&j, "SecretString").map(|x| x.plain())
    } else if let Some((v, n)) = name.trim().strip_prefix("azure:").and_then(|r| r.split_once('/')) {
        let at = Some(env_get("AZURE_VAULT_ENDPOINT")).filter(|u| !u.is_empty()).map(|u| u.trim_end_matches('/').to_string()).unwrap_or_else(|| format!("https://{}.vault.azure.net", cloud_code(v, false)));
        let s = cloud_ask("GET", &format!("{}/secrets/{}?api-version=7.4", at, cloud_code(n, false)), &[("Authorization".into(), format!("Bearer {}", azure_token("https://vault.azure.net", line)))], &Load::No, None, 30, line).unwrap_or_else(|e| die(line, format!("I couldn't reach the vault {} ({}).", v, e), "check its name."));
        if s.code != 200 { cloud_no("Azure's Key Vault", &s, line) }
        jparse(&s.body).and_then(|j| jdig(&j, "value").map(|x| x.plain()))
    } else {
        die(line, format!("I don't know where the secret \"{}\" is.", name), "write  \"aws:name\"  or  \"azure:vault/name\"")
    };
    let v = v.unwrap_or_else(|| die(line, format!("The secret {} isn't text.", name), "save it as text."));
    let mut all = HAD.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|h| h.0 != name);
    all.push((name.to_string(), v.clone(), std::time::Instant::now()));
    v
}

// jobs that wait in a line, for whichever copy of the program has time. A job that isn't  queue_done  comes back for someone else
thread_local! { static JOB: RefCell<(String, String, String)> = const { RefCell::new((String::new(), String::new(), String::new())) }; }
fn queue_azure(q: &str) -> Option<(String, String)> {
    let r = q.trim().strip_prefix("https://")?;
    let (host, name) = r.split_once('/')?;
    Some((host.strip_suffix(".queue.core.windows.net")?.to_string(), name.trim_matches('/').to_string()))
}
fn queue_region(q: &str, line: usize) -> String {
    let host = q.trim().strip_prefix("https://").and_then(|r| r.split('/').next()).unwrap_or("");
    if !q.trim().starts_with("http") { die(line, format!("\"{}\" isn't the address of a queue.", q), "copy it from Amazon SQS, or from Azure like: \"https://my-account.queue.core.windows.net/orders\"") }
    host.strip_prefix("sqs.").and_then(|h| h.split('.').next()).map_or_else(|| aws_region(line), |r| r.to_string())
}
fn w_queue_add(line: usize, q: &str, text: &str) {
    if pretended("ADD", q, text, line).is_some() { return; }
    if let Some((a, n)) = queue_azure(q) {
        let body = format!("<QueueMessage><MessageText>{}</MessageText></QueueMessage>", html_safe(text));
        let s = azure_ask("queue", &a, "POST", &format!("{}/messages", n), &[], &[], &Load::Text(&body), None, line);
        if s.code != 201 { cloud_no("Azure's queue", &s, line) }
        return;
    }
    aws_say("sqs", &queue_region(q, line), "AmazonSQS.SendMessage", "1.0", &format!("{{\"QueueUrl\":{},\"MessageBody\":{}}}", jquote(q.trim()), jquote(text)), "Amazon's queue", line);
}
// the next job, or "" when there isn't one (it waits up to 10 seconds for one to come)
fn w_queue_next(line: usize, q: &str) -> String {
    if let Some(t) = pretended("NEXT", q, "", line) { return t; }
    if let Some((a, n)) = queue_azure(q) {
        for i in 0..10 {
            let s = azure_ask("queue", &a, "GET", &format!("{}/messages", n), &[("numofmessages", "1"), ("visibilitytimeout", "300")], &[], &Load::No, None, line);
            if s.code != 200 { cloud_no("Azure's queue", &s, line) }
            let g = |t: &str| cloud_xml(&s.body, t).into_iter().next().unwrap_or_default();
            if !g("MessageId").is_empty() {
                JOB.with(|j| *j.borrow_mut() = (q.to_string(), g("MessageId"), g("PopReceipt")));
                return g("MessageText");
            }
            if i < 9 && !STOPPING.load(std::sync::atomic::Ordering::Relaxed) { std::thread::sleep(std::time::Duration::from_secs(1)); }
        }
        return String::new();
    }
    let j = aws_say("sqs", &queue_region(q, line), "AmazonSQS.ReceiveMessage", "1.0", &format!("{{\"QueueUrl\":{},\"MaxNumberOfMessages\":1,\"WaitTimeSeconds\":10,\"VisibilityTimeout\":300}}", jquote(q.trim())), "Amazon's queue", line);
    let g = |n: &str| jdig(&j, &format!("Messages.0.{}", n)).map_or(String::new(), |x| x.plain());
    JOB.with(|k| *k.borrow_mut() = (q.to_string(), String::new(), g("ReceiptHandle")));
    g("Body")
}
fn w_queue_done(line: usize) {
    let (q, id, mark) = JOB.with(|j| std::mem::take(&mut *j.borrow_mut()));
    if mark.is_empty() {
        if FAKES.lock().unwrap_or_else(|e| e.into_inner()).is_empty() { die(line, "There's no job to finish.".into(), "take one first, with  job = queue_next(orders)") }
        return;
    }
    if let Some((a, n)) = queue_azure(&q) {
        let s = azure_ask("queue", &a, "DELETE", &format!("{}/messages/{}", n, id), &[("popreceipt", &mark)], &[], &Load::No, None, line);
        if s.code >= 300 && s.code != 404 { cloud_no("Azure's queue", &s, line) }
        return;
    }
    aws_say("sqs", &queue_region(&q, line), "AmazonSQS.DeleteMessage", "1.0", &format!("{{\"QueueUrl\":{},\"ReceiptHandle\":{}}}", jquote(q.trim()), jquote(&mark)), "Amazon's queue", line);
}

// bedrock("global.anthropic.claude-haiku-5-5", "Say this in Hindi: hello", "You are a translator")
fn w_bedrock(line: usize, model: &str, ask: &str, how: &str) -> String {
    if let Some(t) = pretended("ASK", &format!("bedrock:{}", model.trim()), ask, line) { return t; }
    let r = aws_region(line);
    let base = aws_at("bedrock-runtime", &r);
    let url = format!("{}/model/{}/converse", base, cloud_code(model.trim(), false));
    let body = format!("{{\"messages\":[{{\"role\":\"user\",\"content\":[{{\"text\":{}}}]}}]{},\"inferenceConfig\":{{\"maxTokens\":4096}}}}", jquote(ask), if how.trim().is_empty() { String::new() } else { format!(",\"system\":[{{\"text\":{}}}]", jquote(how)) });
    let h = [("Content-Type".to_string(), "application/json".to_string())];
    let key = env_get("AWS_BEARER_TOKEN_BEDROCK");
    let s = if key.trim().is_empty() {
        aws_ask("Bedrock", "bedrock", &r, "POST", &url, &h, &Load::Text(&body), None, line)
    } else {
        let h = [h[0].clone(), ("Authorization".to_string(), format!("Bearer {}", key.trim()))];
        cloud_ask("POST", &url, &h, &Load::Text(&body), None, 300, line).unwrap_or_else(|e| die(line, format!("I couldn't reach Bedrock ({}).", e), "check your internet, and the region."))
    };
    if s.code != 200 { cloud_no("Bedrock", &s, line) }
    let j = jparse(&s.body).unwrap_or(J::Null);
    let t: String = match jdig(&j, "output.message.content") { Some(J::Arr(v)) => v.iter().filter_map(|p| jdig(p, "text")).map(|x| x.plain()).collect(), _ => String::new() };
    if t.is_empty() { die(line, format!("The model gave no answer ({}).", jdig(&j, "stopReason").map_or("no reason".into(), |x| x.plain())), "ask it another way.") }
    t
}
// azure_ai("my-model", "Say this in Hindi: hello"):  a model you put online in Azure, at the address in AZURE_OPENAI_ENDPOINT
fn w_azure_ai(line: usize, model: &str, ask: &str, how: &str) -> String {
    if let Some(t) = pretended("ASK", &format!("azure:{}", model.trim()), ask, line) { return t; }
    let base = env_get("AZURE_OPENAI_ENDPOINT");
    if base.trim().is_empty() { die(line, "I don't know where your Azure models are.".into(), "put the address in the setting AZURE_OPENAI_ENDPOINT, like: https://my-company.openai.azure.com") }
    let key = env_get("AZURE_OPENAI_API_KEY");
    let who = if key.trim().is_empty() { ("Authorization".to_string(), format!("Bearer {}", azure_token("https://cognitiveservices.azure.com", line))) } else { ("api-key".to_string(), key.trim().to_string()) };
    let first = if how.trim().is_empty() { String::new() } else { format!("{{\"role\":\"system\",\"content\":{}}},", jquote(how)) };
    let body = format!("{{\"messages\":[{}{{\"role\":\"user\",\"content\":{}}}]}}", first, jquote(ask));
    let s = cloud_ask("POST", &format!("{}/openai/deployments/{}/chat/completions?api-version=2024-10-21", base.trim().trim_end_matches('/'), cloud_code(model.trim(), false)), &[("Content-Type".into(), "application/json".into()), who], &Load::Text(&body), None, 300, line).unwrap_or_else(|e| die(line, format!("I couldn't reach Azure ({}).", e), "check AZURE_OPENAI_ENDPOINT."));
    if s.code != 200 { cloud_no("Azure's model", &s, line) }
    let t = jparse(&s.body).and_then(|j| jdig(&j, "choices.0.message.content").map(|x| x.plain())).unwrap_or_default();
    if t.is_empty() { die(line, "The model gave no answer.".into(), "ask it another way.") }
    t
}
