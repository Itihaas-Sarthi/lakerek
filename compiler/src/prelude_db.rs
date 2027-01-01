
// ---- a real database: SQLite, the one inside phones, browsers and planes. It comes with Windows, Mac and most Linux ----
enum DbArg { N(f64), T(String) }
type DbPtr = *mut std::ffi::c_void;
macro_rules! db_fn {
    ($name:literal, fn($($t:ty),*) $(-> $r:ty)?) => {{
        static F: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        let p = *F.get_or_init(|| unsafe { db_find_in(db_lib(), concat!($name, "\0").as_ptr() as *const std::ffi::c_char) as usize });
        unsafe { std::mem::transmute::<usize, extern "C" fn($($t),*) $(-> $r)?>(p) }
    }};
}
struct Db {
    db: DbPtr,
    pg: Option<Pg>, // PostgreSQL. Then there's no SQLite pointer
    deep: usize,
    changed: f64,
}
unsafe impl Send for Db {} // SQLite does its own locking
static DB_ONE: std::sync::Mutex<Option<Db>> = std::sync::Mutex::new(None);
static DB_FILE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new()); // what's open now
static DB_READY: std::sync::Mutex<Option<std::collections::HashSet<String>>> = std::sync::Mutex::new(None); // the tables that are there
static DB_KEEPS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false); // keep_history()
thread_local! {
    static DB_HOLD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    // a visitor who only reads has a line of their own, so nobody waits for them
    static DB_MINE: RefCell<(Option<Db>, String)> = const { RefCell::new((None, String::new())) };
}
struct DbAt;
static DB: DbAt = DbAt;
impl DbAt {
    fn with<R>(&self, f: impl FnOnce(&mut Option<Db>) -> R) -> R {
        if FREE.with(|f| f.get()) {
            return DB_MINE.with(|d| f(&mut d.borrow_mut().0));
        }
        f(&mut DB_ONE.lock().unwrap_or_else(|e| e.into_inner()))
    }
}
fn db_is_pg() -> bool { DB.with(|d| d.as_ref().map_or(false, |d| d.pg.is_some())) }
impl Drop for Db {
    fn drop(&mut self) {
        if !self.db.is_null() {
            db_fn!("sqlite3_close_v2", fn(DbPtr) -> i32)(self.db);
        }
    }
}
// everything a visitor reads is from one moment, even while others are writing
fn db_free_begin() -> bool {
    let file = DB_FILE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if file.is_empty() || file == ":memory:" {
        return false;
    }
    let fresh = DB_MINE.with(|d| { let mut d = d.borrow_mut(); if d.1 != file || d.0.as_ref().map_or(true, |x| x.pg.as_ref().map_or(false, |p| p.broken)) { *d = (None, file.clone()); true } else { false } });
    if fresh {
        match db_line(&file) { Ok(d) => DB_MINE.with(|m| m.borrow_mut().0 = Some(d)), Err(_) => return false }
    }
    if fresh && !db_is_pg() {
        let _ = db_try("PRAGMA query_only = ON", &[]);
    }
    let sql = if db_is_pg() { "BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY" } else { "BEGIN" };
    db_try(sql, &[]).is_ok()
}
fn db_free_end() {
    if db_try("ROLLBACK", &[]).is_err() {
        DB_MINE.with(|m| m.borrow_mut().0 = None);
    }
}
fn db_well() -> bool {
    if matches!(DB_FILE.lock().unwrap_or_else(|e| e.into_inner()).as_str(), "" | ":memory:") {
        return true;
    }
    let was = FREE.with(|f| f.replace(true));
    let ok = (0..2).any(|_| db_free_begin() && { let ok = db_try("SELECT 1", &[]).is_ok(); db_free_end(); ok });
    FREE.with(|f| f.set(was));
    ok
}
#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    #[link_name = "LoadLibraryExW"]
    fn db_open_lib(n: *const u16, file: DbPtr, how: u32) -> DbPtr;
    #[link_name = "GetProcAddress"]
    fn db_find_in(m: DbPtr, n: *const std::ffi::c_char) -> DbPtr;
}
#[cfg(unix)]
#[cfg_attr(target_os = "linux", link(name = "dl"))]
extern "C" {
    #[link_name = "dlopen"]
    fn db_open_lib(n: *const std::ffi::c_char, f: i32) -> DbPtr;
    #[link_name = "dlsym"]
    fn db_find_in(m: DbPtr, n: *const std::ffi::c_char) -> DbPtr;
}
fn db_lib() -> DbPtr {
    static LIB: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *LIB.get_or_init(|| {
        let names: &[&str] = if cfg!(windows) { &["winsqlite3.dll", "sqlite3.dll"] } else if cfg!(target_os = "macos") { &["/usr/lib/libsqlite3.dylib", "libsqlite3.dylib"] } else { &["libsqlite3.so.0", "libsqlite3.so"] };
        for n in names {
            // the one that comes with Windows, or one next to the program. Never one that some other program left on the way
            #[cfg(windows)]
            let m = unsafe { db_open_lib(n.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>().as_ptr(), std::ptr::null_mut(), 0x800 | 0x200) };
            #[cfg(unix)]
            let m = unsafe { db_open_lib(std::ffi::CString::new(*n).unwrap().as_ptr(), 2) };
            if !m.is_null() {
                return m as usize;
            }
        }
        0
    }) as DbPtr
}
fn db_said(db: DbPtr) -> String {
    let p = db_fn!("sqlite3_errmsg", fn(DbPtr) -> *const std::ffi::c_char)(db);
    if p.is_null() { String::new() } else { unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}
fn db_line(file: &str) -> Result<Db, (String, &'static str)> {
    if file.starts_with("postgres://") || file.starts_with("postgresql://") {
        let at = pg_at(file).map_err(|e| (format!("I can't use that database address: {}.", e), "it looks like:  postgres://sam:secret@db.example.com/shop"))?;
        let name = format!("{} on {}", at.base, at.host); // never the password
        let p = Pg::open(at).map_err(|e| (format!("I can't open the database {}: {}.", name, e), "check the address, the name and the password, and that the database is running."))?;
        return Ok(Db { db: std::ptr::null_mut(), pg: Some(p), deep: 0, changed: 0.0 });
    }
    if let Some((k, _)) = file.split_once("://") {
        return Err((format!("I don't know databases that start with \"{}\".", k), "use a file, like \"shop.db\", or PostgreSQL, like \"postgres://sam:secret@localhost/shop\""));
    }
    if db_lib().is_null() {
        return Err(("I can't find SQLite, the database, on this computer.".into(), "on Linux:  sudo apt install libsqlite3-0 .  Windows 10 and newer and Macs have it already."));
    }
    let mut db: DbPtr = std::ptr::null_mut();
    let name = std::ffi::CString::new(file.replace('\0', "")).unwrap();
    let r = db_fn!("sqlite3_open_v2", fn(*const std::ffi::c_char, *mut DbPtr, i32, *const std::ffi::c_char) -> i32)(name.as_ptr(), &mut db, 0x10006, std::ptr::null());
    if r != 0 {
        let said = db_said(db);
        db_fn!("sqlite3_close_v2", fn(DbPtr) -> i32)(db);
        return Err((format!("I can't open the database \"{}\": {}.", file, said), "check the name, and that its folder is there."));
    }
    db_fn!("sqlite3_busy_timeout", fn(DbPtr, i32) -> i32)(db, 5000);
    Ok(Db { db, pg: None, deep: 0, changed: 0.0 })
}
fn open_database(file: &str, line: usize) {
    close_database();
    let d = db_line(file).unwrap_or_else(|(m, fix)| die(line, m, fix));
    DB.with(|x| *x = Some(d));
    *DB_FILE.lock().unwrap_or_else(|e| e.into_inner()) = file.to_string();
    *WELL.lock().unwrap_or_else(|e| e.into_inner()) = Some(db_well);
    if !db_is_pg() {
        // many programs can read while one writes, and links between tables are checked
        db_go("PRAGMA journal_mode = WAL", vec![], line);
        db_go("PRAGMA foreign_keys = ON", vec![], line);
    }
}
fn close_database() {
    DB.with(|d| d.take());
    DB_FILE.lock().unwrap_or_else(|e| e.into_inner()).clear();
    *DB_READY.lock().unwrap_or_else(|e| e.into_inner()) = None;
}
fn db_there(line: usize) {
    if DB.with(|d| d.is_some()) {
        return;
    }
    if TESTING.load(std::sync::atomic::Ordering::Relaxed) {
        // a test gets an empty database. LAKEREK_TEST_DB=postgres://...  makes that an empty corner of a real PostgreSQL
        match std::env::var("LAKEREK_TEST_DB") {
            Ok(at) if !at.is_empty() => {
                open_database(&at, line);
                db_go("DROP SCHEMA IF EXISTS lakerek_test CASCADE", vec![], line);
                db_go("CREATE SCHEMA lakerek_test", vec![], line);
                db_go("SET search_path TO lakerek_test", vec![], line);
            }
            _ => open_database(":memory:", line),
        }
        *AFTER_TEST.lock().unwrap_or_else(|e| e.into_inner()) = Some(|| {
            if db_is_pg() { let _ = db_try("DROP SCHEMA IF EXISTS lakerek_test CASCADE", &[]); }
            close_database();
            DB_KEEPS.store(false, std::sync::atomic::Ordering::Relaxed);
        });
        return;
    }
    die(line, "No database is open yet.".into(), "open one first, like: open_database(\"shop.db\")")
}
type DbRows = Vec<Vec<(String, J)>>;
// runs one line of SQL and gives every row as names and values. The inputs go in separately, so text can never become SQL
fn db_go(sql: &str, args: Vec<DbArg>, line: usize) -> DbRows {
    db_there(line);
    let mut r = db_try(sql, &args);
    // the server was restarted, or the line was quiet for too long: once more, on a new one. Never halfway something
    if r.is_err() && DB.with(|d| d.as_ref().map_or(false, |d| d.deep == 0 && d.pg.as_ref().map_or(false, |p| p.broken))) && !FREE.with(|f| f.get()) {
        let file = DB_FILE.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Ok(d) = db_line(&file) {
            DB.with(|x| *x = Some(d));
            if matches!(sql.trim_start().get(..6).map(|s| s.to_lowercase()).as_deref(), Some("select")) {
                r = db_try(sql, &args);
            }
        }
    }
    // something a visitor on their own line can't do: the program does it again, with a turn
    if r.is_err() && FREE.with(|f| f.get()) {
        AGAIN.with(|a| a.set(true));
    }
    r.unwrap_or_else(|(m, fix)| die(line, m, fix))
}
fn db_count(want: usize, got: usize) -> (String, &'static str) {
    (format!("This SQL has {} `?` in it, but got {} value{}.", want, got, if got == 1 { "" } else { "s" }), "give one value for each ? , in the same order.")
}
fn db_try(sql: &str, args: &[DbArg]) -> Result<DbRows, (String, &'static str)> {
    let pg = DB.with(|d| {
        let d = d.as_mut()?;
        let p = d.pg.as_mut()?;
        let (text, want) = pg_marks(sql);
        if want != args.len() {
            return Some(Err(db_count(want, args.len())));
        }
        Some(p.go(&text, args).map(|x| { d.changed = x.changed; x.rows }).map_err(|e| (format!("The database said no: {}.", e), "nothing was changed by this line.")))
    });
    if let Some(r) = pg {
        return r;
    }
    let Some(db) = DB.with(|d| d.as_ref().map(|d| d.db)) else { return Err(("No database is open.".into(), "")) };
    let text = std::ffi::CString::new(sql.replace('\0', "")).unwrap();
    let (mut st, mut rest): (DbPtr, *const std::ffi::c_char) = (std::ptr::null_mut(), std::ptr::null());
    if db_fn!("sqlite3_prepare_v2", fn(DbPtr, *const std::ffi::c_char, i32, *mut DbPtr, *mut *const std::ffi::c_char) -> i32)(db, text.as_ptr(), -1, &mut st, &mut rest) != 0 {
        return Err((format!("The database doesn't understand this: {}.", db_said(db)), "check the SQL for a typo, and that the table and its columns are there."));
    }
    let done = |st: DbPtr| { db_fn!("sqlite3_finalize", fn(DbPtr) -> i32)(st); };
    if !rest.is_null() && !unsafe { std::ffi::CStr::from_ptr(rest) }.to_string_lossy().trim().trim_matches(';').trim().is_empty() {
        done(st);
        return Err(("This has more than one line of SQL in it.".into(), "use db_run once for each one."));
    }
    if st.is_null() {
        return Ok(vec![]);
    }
    let want = db_fn!("sqlite3_bind_parameter_count", fn(DbPtr) -> i32)(st) as usize;
    if want != args.len() {
        done(st);
        return Err(db_count(want, args.len()));
    }
    for (i, a) in args.iter().enumerate() {
        let at = i as i32 + 1;
        match a {
            DbArg::N(x) if x.fract() == 0.0 && x.abs() < 9e15 => db_fn!("sqlite3_bind_int64", fn(DbPtr, i32, i64) -> i32)(st, at, *x as i64),
            DbArg::N(x) => db_fn!("sqlite3_bind_double", fn(DbPtr, i32, f64) -> i32)(st, at, *x),
            DbArg::T(t) => db_fn!("sqlite3_bind_text", fn(DbPtr, i32, *const u8, i32, isize) -> i32)(st, at, t.as_ptr(), t.len() as i32, -1),
        };
    }
    let mut out = Vec::new();
    let n = db_fn!("sqlite3_column_count", fn(DbPtr) -> i32)(st);
    let names: Vec<String> = (0..n).map(|i| unsafe { std::ffi::CStr::from_ptr(db_fn!("sqlite3_column_name", fn(DbPtr, i32) -> *const std::ffi::c_char)(st, i)) }.to_string_lossy().into_owned()).collect();
    loop {
        match db_fn!("sqlite3_step", fn(DbPtr) -> i32)(st) {
            100 => out.push((0..n).map(|i| (names[i as usize].clone(), match db_fn!("sqlite3_column_type", fn(DbPtr, i32) -> i32)(st, i) {
                1 => J::Num(db_fn!("sqlite3_column_int64", fn(DbPtr, i32) -> i64)(st, i) as f64),
                2 => J::Num(db_fn!("sqlite3_column_double", fn(DbPtr, i32) -> f64)(st, i)),
                5 => J::Null,
                _ => {
                    let p = db_fn!("sqlite3_column_text", fn(DbPtr, i32) -> *const u8)(st, i);
                    let len = db_fn!("sqlite3_column_bytes", fn(DbPtr, i32) -> i32)(st, i) as usize;
                    J::Str(if p.is_null() { String::new() } else { String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(p, len) }).into_owned() })
                }
            })).collect()),
            101 => break,
            r => {
                let said = db_said(db);
                done(st);
                return Err((format!("The database said no: {}.", said), if r == 5 { "another program is using it. Try again in a moment." } else { "nothing was changed by this line." }));
            }
        }
    }
    done(st);
    let n = db_fn!("sqlite3_changes", fn(DbPtr) -> i32)(db) as f64;
    DB.with(|d| if let Some(d) = d.as_mut() { d.changed = n; });
    Ok(out)
}
fn db_changed() -> f64 { DB.with(|d| d.as_ref().map_or(0.0, |d| d.changed)) }
fn db_run(sql: &str, args: Vec<DbArg>, line: usize) -> f64 {
    let word = sql.trim_start().split_whitespace().next().unwrap_or("").to_lowercase();
    if matches!(word.as_str(), "begin" | "commit" | "rollback" | "end") {
        die(line, format!("Lakerek does `{}` for you.", word), "put the lines that belong together between  all or nothing  and  end all");
    }
    db_go(sql, args, line);
    if matches!(word.as_str(), "insert" | "update" | "delete" | "replace") { db_changed() } else { 0.0 }
}
fn db_one(sql: &str, args: Vec<DbArg>, line: usize) -> Option<J> {
    db_go(sql, args, line).into_iter().next().and_then(|r| r.into_iter().next()).map(|x| x.1).filter(|j| !matches!(j, J::Null))
}
fn db_number(sql: &str, args: Vec<DbArg>, line: usize) -> f64 {
    match db_one(sql, args, line) {
        None => 0.0,
        Some(J::Num(n)) => n,
        Some(j) => { let t = db_plain(j); t.trim().parse().unwrap_or_else(|_| die(line, format!("The database gave the text \"{}\" here, not a number.", t), "use db_text for text.")) }
    }
}
fn db_text(sql: &str, args: Vec<DbArg>, line: usize) -> String { db_one(sql, args, line).map_or(String::new(), db_plain) }
fn db_plain(j: J) -> String { match j { J::Str(s) => s, j => j.text() } }
fn db_name(n: &str) -> String { format!("\"{}\"", n.replace('"', "\"\"")) }
// each thing has a table with its own name, made the first time it's used. A new part gets a new column
fn db_table(thing: &str, parts: &[(&str, &str)], line: usize) {
    db_there(line);
    if DB_READY.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map_or(false, |r| r.contains(thing)) {
        return;
    }
    let pg = db_is_pg();
    let kind = |k: &str| if pg && k == "REAL" { "NUMERIC".to_string() } else { k.to_string() };
    let col = |p: &(&str, &str)| if p.0 == "id" && p.1 == "REAL" { if pg { "\"id\" BIGSERIAL PRIMARY KEY".to_string() } else { "\"id\" INTEGER PRIMARY KEY".to_string() } } else { format!("{} {}", db_name(p.0), kind(p.1)) };
    let free = FREE.with(|f| f.get());
    if !free {
    db_go(&format!("CREATE TABLE IF NOT EXISTS {} ({})", db_name(thing), parts.iter().map(col).collect::<Vec<_>>().join(", ")), vec![], line);
    }
    let have: Vec<String> = if pg {
        db_go("SELECT column_name AS name FROM information_schema.columns WHERE table_name = ? AND table_schema = ANY (current_schemas(false))", vec![DbArg::T(thing.to_string())], line)
    } else {
        db_go(&format!("PRAGMA table_info({})", db_name(thing)), vec![], line)
    }.into_iter().filter_map(|r| r.into_iter().find(|x| x.0 == "name")).map(|x| db_plain(x.1).to_lowercase()).collect();
    for p in parts.iter().filter(|p| !have.contains(&p.0.to_lowercase())) {
        if free {
            AGAIN.with(|a| a.set(true)); // making a table, or a column, takes a turn
            die(line, "This needs a turn.".into(), "");
        }
        db_go(&format!("ALTER TABLE {} ADD COLUMN {} {}", db_name(thing), db_name(p.0), kind(p.1)), vec![], line);
    }
    DB_READY.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).insert(thing.to_string());
}
// db_step "2027-01 phone numbers", "alter table customer add phone text":   once on every database, in this order, and never again
fn w_db_step(line: usize, name: &str, sql: &str) {
    db_there(line);
    db_go("CREATE TABLE IF NOT EXISTS db_steps (name TEXT PRIMARY KEY, at TEXT, sql TEXT)", vec![], line);
    if let Some(r) = db_go("SELECT sql FROM db_steps WHERE name = ?", vec![DbArg::T(name.to_string())], line).into_iter().next() {
        if r.into_iter().next().map_or(false, |x| db_plain(x.1) != sql) {
            die(line, format!("The step \"{}\" was already done on this database, with other SQL in it.", name), "leave steps that are done as they are, and add a new step below them.");
        }
        return;
    }
    db_begin(line);
    // two copies of the program that start at the same moment: only one of them writes the name down
    let r = db_try("INSERT INTO db_steps (name, at, sql) VALUES (?, ?, ?)", &[DbArg::T(name.to_string()), DbArg::T(utc_now()), DbArg::T(sql.to_string())]).and_then(|_| db_try(sql, &[]));
    match r {
        Ok(_) => db_keep(line),
        Err((m, fix)) => {
            db_undo(line);
            die(line, format!("The step \"{}\" didn't work, so none of it happened. {}", name, m), fix)
        }
    }
}
// keep_history(): every change made with  db_add, db_change  and  db_remove  is written down too, in the table  history
fn w_keep_history(line: usize) {
    DB_KEEPS.store(true, std::sync::atomic::Ordering::Relaxed);
    db_there(line);
    let id = if db_is_pg() { "BIGSERIAL PRIMARY KEY" } else { "INTEGER PRIMARY KEY" };
    db_go(&format!("CREATE TABLE IF NOT EXISTS history (id {}, at TEXT, who TEXT, what TEXT, thing TEXT, thing_id {}, was TEXT, now TEXT)", id, if db_is_pg() { "NUMERIC" } else { "REAL" }), vec![], line);
}
// the change and its line in the history: both, or neither
fn db_noted<R>(what: &str, thing: &str, id: f64, now: &str, line: usize, f: impl FnOnce() -> (R, f64)) -> R {
    if !DB_KEEPS.load(std::sync::atomic::Ordering::Relaxed) || thing == "history" {
        return f().0;
    }
    db_begin(line);
    TRY_DEPTH.with(|d| d.set(d.get() + 1));
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let was = if what == "added" { String::new() } else { let t = db_rows(&format!("SELECT * FROM {} WHERE \"id\" = ?", db_name(thing)), vec![DbArg::N(id)], line); t[1..t.len() - 1].to_string() };
        let (r, id) = f();
        let who = WHO_IS.with(|w| w.borrow().clone());
        db_go("INSERT INTO history (at, who, what, thing, thing_id, was, now) VALUES (?, ?, ?, ?, ?, ?, ?)", vec![DbArg::T(utc_now()), DbArg::T(who), DbArg::T(what.into()), DbArg::T(thing.into()), DbArg::N(id), DbArg::T(was), DbArg::T(now.into())], line);
        r
    }));
    TRY_DEPTH.with(|d| d.set(d.get() - 1));
    match r {
        Ok(r) => { db_keep(line); r }
        Err(_) => {
            db_undo(line);
            die(line, PROBLEM.with(|p| p.borrow().clone()), "nothing was changed.")
        }
    }
}
fn db_values(json: &str) -> Vec<(String, DbArg)> {
    match jparse(json) {
        Some(J::Obj(v)) => v.into_iter().map(|(k, j)| (k, match &j { J::Num(n) => DbArg::N(*n), J::Bool(b) => DbArg::N(*b as i32 as f64), J::Str(s) => DbArg::T(s.clone()), _ => DbArg::T(j.text()) })).collect(),
        _ => vec![],
    }
}
fn db_add(thing: &str, json: &str, line: usize) -> f64 {
    db_noted("added", thing, 0.0, json, line, || { let id = db_add_one(thing, json, line); (id, id) })
}
fn db_add_one(thing: &str, json: &str, line: usize) -> f64 {
    let all = db_values(json);
    let own_id = all.iter().any(|x| x.0 == "id" && matches!(x.1, DbArg::N(_)));
    let (names, args): (Vec<String>, Vec<DbArg>) = all.into_iter().filter(|x| x.0 != "id" || !matches!(x.1, DbArg::N(n) if n == 0.0)).unzip();
    let sql = if names.is_empty() { format!("INSERT INTO {} DEFAULT VALUES", db_name(thing)) } else { format!("INSERT INTO {} ({}) VALUES ({})", db_name(thing), names.iter().map(|n| db_name(n)).collect::<Vec<_>>().join(", "), vec!["?"; names.len()].join(", ")) };
    if db_is_pg() {
        let r = db_go(&format!("{}{}", sql, if own_id { " RETURNING \"id\"" } else { "" }), args, line);
        return match r.into_iter().next().and_then(|r| r.into_iter().next()) { Some((_, J::Num(n))) => n, _ => 0.0 };
    }
    db_go(&sql, args, line);
    db_fn!("sqlite3_last_insert_rowid", fn(DbPtr) -> i64)(DB.with(|d| d.as_ref().unwrap().db)) as f64
}
fn db_change(thing: &str, json: &str, line: usize) {
    let (mut id, mut names, mut args) = (0.0, Vec::new(), Vec::new());
    for (n, v) in db_values(json) {
        if n == "id" {
            if let DbArg::N(x) = v { id = x; }
        } else {
            names.push(format!("{} = ?", db_name(&n)));
            args.push(v);
        }
    }
    args.push(DbArg::N(id));
    db_noted("changed", thing, id, json, line, || {
        db_go(&format!("UPDATE {} SET {} WHERE \"id\" = ?", db_name(thing), names.join(", ")), args, line);
        if db_changed() == 0.0 {
            die(line, format!("The database has no {} with the id {}.", thing, numtxt(id)), "add it first, with  db_add");
        }
        ((), id)
    })
}
fn db_remove(thing: &str, id: f64, line: usize) {
    db_noted("removed", thing, id, "", line, || { db_go(&format!("DELETE FROM {} WHERE \"id\" = ?", db_name(thing)), vec![DbArg::N(id)], line); ((), id) })
}
fn db_select(thing: &str, sql: &str) -> String {
    let first = sql.trim_start().split_whitespace().next().unwrap_or("").to_lowercase();
    if matches!(first.as_str(), "" | "where" | "order" | "limit" | "group") { format!("SELECT * FROM {} {}", db_name(thing), sql) } else { sql.to_string() }
}
fn db_rows(sql: &str, args: Vec<DbArg>, line: usize) -> String {
    let rows = db_go(sql, args, line);
    let cell = |j: &J| match j { J::Num(n) => if n.is_finite() { numtxt(*n) } else { "null".into() }, J::Str(s) => jquote(s), _ => "null".into() };
    format!("[{}]", rows.iter().map(|r| format!("{{{}}}", r.iter().map(|(k, v)| format!("{}:{}", jquote(k), cell(v))).collect::<Vec<_>>().join(","))).collect::<Vec<_>>().join(","))
}
// all or nothing: one inside another is a part of the first
fn db_begin(line: usize) {
    db_there(line);
    let n = DB.with(|d| { let d = d.as_mut().unwrap(); d.deep += 1; d.deep });
    DB_HOLD.with(|h| h.set(true));
    if n == 1 { db_go(if db_is_pg() { "BEGIN" } else { "BEGIN IMMEDIATE" }, vec![], line); } else { db_go(&format!("SAVEPOINT s{}", n), vec![], line); }
}
fn db_less() -> usize { DB.with(|d| d.as_mut().map_or(1, |d| { d.deep = d.deep.saturating_sub(1); d.deep + 1 })) }
fn db_keep(line: usize) {
    let n = db_less();
    if n > 1 {
        db_go(&format!("RELEASE s{}", n), vec![], line);
        return;
    }
    let r = db_try("COMMIT", &[]);
    if r.is_err() {
        let _ = db_try("ROLLBACK", &[]);
    }
    DB_HOLD.with(|h| h.set(false));
    if let Err((m, _)) = r {
        die(line, m, "none of it happened.")
    }
}
fn db_undo(_line: usize) {
    let n = db_less();
    *DB_READY.lock().unwrap_or_else(|e| e.into_inner()) = None;
    // when the line to the server broke, it has already undone everything itself
    if n == 1 {
        let _ = db_try("ROLLBACK", &[]);
        DB_HOLD.with(|h| h.set(false));
    } else {
        let _ = db_try(&format!("ROLLBACK TO s{}", n), &[]);
        let _ = db_try(&format!("RELEASE s{}", n), &[]);
    }
}
