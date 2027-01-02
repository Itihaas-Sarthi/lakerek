// Lakerek compiler: reads .lak files, checks them, and turns them into a native .exe.
// Pipeline: lex (words -> tokens) -> parse (tokens -> tree) -> check (work out types)
//           -> generate native code (via Rust's optimiser, LLVM).

mod kinds;
mod maybe;
mod library;
mod packs;
mod live;
mod child;
mod logic;
mod play;
mod prove;
mod qr;
mod tryout;
mod cloud;
mod easy;
mod explain;
mod counts;
mod fix;
mod mend;
mod foreign;
mod look;
mod looks;
mod plain;
mod folder;
mod pynames;
mod site;
mod sugar;
mod native;
mod tools;
mod work;
mod names;
mod slim;
mod beside;
mod numbers;
mod quick;
mod tables;
mod convert;
mod convert_js;
mod convert_kinds;
mod convert_py;
mod convert_say;
mod convert_web;
mod convert_write;
mod trust;
mod wide;
mod ship;
mod rpc;
mod editor_words;
mod lsp;
mod dap;

use std::collections::{HashMap, HashSet};
use std::io::{IsTerminal, Read};
use std::path::{Path, PathBuf};
use std::process::Command;

// where  saved  variables are kept: star_patrol.lak  ->  star_patrol_saved.json
static PROGRAM: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
fn keep_file() -> String {
    let n = PROGRAM.lock().unwrap_or_else(|e| e.into_inner()).clone();
    format!("{}_saved.json", if n.is_empty() { "program" } else { &n })
}
const VERSION: &str = "4.2.1";
// `lakerek debug`: stop before every line
// the playground's Watch button: note every line that runs, with what every variable holds
static WATCH_MODE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static DEBUG_MODE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
// `lakerek test`: run the test blocks instead of the program
static TEST_MODE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
// `lakerek cloud`: browser code, but for a server program that runs on Cloudflare
static CLOUD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn cloud_on() -> bool { CLOUD.load(std::sync::atomic::Ordering::Relaxed) }
// the browser code a page needs: the part about sharing only comes along when something is shared
fn runtime_for(js: &[&str]) -> String {
    let shares = js.iter().any(|j| !j.starts_with("const LIVE = [];") || j.contains("$people()"));
    used_only(if shares { RUNTIME_JS } else { RUNTIME_JS.split("\n// ---- live: ").next().unwrap() }, js)
}
// Leaves out what these pages never use, so they open faster. A function, or a name for a plain value, stays when its name is
// written anywhere in the pages, or in something else that stays. Lines that do something always stay
fn used_only(run: &str, pages: &[&str]) -> String {
    let words = |t: &str| -> HashSet<String> { t.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '$')).filter(|w| !w.is_empty()).map(String::from).collect() };
    // (the names it makes, its code)
    let mut parts: Vec<(Vec<String>, String)> = Vec::new();
    let mut ticks = false;
    for l in run.lines() {
        let note = !ticks && l.trim_start().starts_with("//");
        let starts = !ticks && !l.is_empty() && !l.starts_with([' ', '}', ')', ']', '.', '?', ':', '+', '|', '&', '`']);
        if note {
            continue;
        }
        if starts || parts.is_empty() {
            let f = l.trim_start_matches("async ").strip_prefix("function ").map(|r| r.trim_start_matches(['*', ' ']));
            let name = |t: &str| t.chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '$')).collect::<String>();
            let names = match (f, l.strip_prefix("const ").and_then(|r| r.split_once(" = "))) {
                (Some(f), _) => vec![name(f)],
                // a name for a plain value or a small function. Anything that calls something stays
                (_, Some((n, v))) if name(n) == n && (v.starts_with(['"', '[', '{', '\'', '/']) || v.starts_with(|c: char| c.is_ascii_digit()) || v.starts_with("new Map()") || v.starts_with("new Set(") || v.starts_with("new WeakMap()") || v.starts_with("(") && v.split_once(')').map_or(false, |x| x.1.trim_start().starts_with("=>")) || v.split_once(" => ").map_or(false, |x| name(x.0.trim_start_matches("async ")) == x.0.trim_start_matches("async "))) => vec![n.to_string()],
                _ => Vec::new(),
            };
            // two on one line:  const a = 1; const b = 2;   or something done after it
            let more = !names.is_empty() && f.is_none() && l.trim_end_matches(';').contains("; ") && !l.contains("=>");
            // const ceiling = a => ..., seconds = () => ...   makes more than one name: the line stays when any of them is used
            let names = if names.is_empty() || f.is_some() { names } else { names.into_iter().chain(names_after(l)).collect() };
            parts.push((if more { Vec::new() } else { names }, String::new()));
        }
        let part = &mut parts.last_mut().unwrap().1;
        part.push_str(l);
        part.push('\n');
        if l.matches('`').count() % 2 == 1 {
            ticks = !ticks;
        }
    }
    let at: HashMap<&str, usize> = parts.iter().enumerate().flat_map(|(i, p)| p.0.iter().map(move |n| (n.as_str(), i))).collect();
    let mut keep: Vec<bool> = parts.iter().map(|p| p.0.is_empty()).collect();
    let mut todo: Vec<HashSet<String>> = pages.iter().map(|p| words(p)).chain(parts.iter().filter(|p| p.0.is_empty()).map(|p| words(&p.1))).collect();
    while let Some(w) = todo.pop() {
        for i in w.iter().filter_map(|w| at.get(w.as_str()).copied()) {
            if !keep[i] {
                keep[i] = true;
                todo.push(words(&parts[i].1));
            }
        }
    }
    parts.iter().zip(&keep).filter(|p| *p.1).map(|p| p.0 .1.as_str()).collect()
}
// the names after the first in  const a = 1, b = 2, c = 3;
fn names_after(l: &str) -> Vec<String> {
    let c: Vec<char> = l.chars().collect();
    let (mut out, mut deep, mut i) = (Vec::new(), 0i32, 0);
    while i < c.len() {
        // a text, or a  /pattern/  where a value starts
        let pattern = c[i] == '/' && c[..i].iter().rev().find(|x| !x.is_whitespace()).map_or(false, |x| "(=,:[!&|?{};>".contains(*x));
        if pattern || matches!(c[i], '"' | '\'' | '`') {
            let (q, mut set) = (c[i], false);
            i += 1;
            while i < c.len() && (c[i] != q || set) {
                if pattern && c[i] == '[' { set = true } else if pattern && c[i] == ']' { set = false }
                i += if c[i] == '\\' { 2 } else { 1 };
            }
        } else {
            match c[i] {
                '(' | '[' | '{' => deep += 1,
                ')' | ']' | '}' => deep -= 1,
                ';' if deep == 0 => break,
                ',' if deep == 0 => {
                    let rest: String = c[i + 1..].iter().collect();
                    if let Some((n, _)) = rest.split_once(" = ") {
                        let n = n.trim();
                        if !n.is_empty() && n.chars().all(|x| x.is_ascii_alphanumeric() || matches!(x, '_' | '$')) { out.push(n.to_string()); }
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    out
}
const RUNTIME_JS: &str = concat!(include_str!("runtime.js"), "\n", include_str!("runtime_gl.js"), "\n", include_str!("runtime_page.js"), "\n", include_str!("runtime_site.js"), "\n", include_str!("runtime_move.js"), "\n", include_str!("runtime_model.js"), "\n", include_str!("runtime_game.js"), "\n", include_str!("runtime_live.js"));
// keeps a browser page awake during long loops
const SKIP: &str = "\u{8}"; // before a `skip`: the main loop of a window program shows its picture here
const JS_TICK: &str = "\u{5}"; // settled by settle_js, once it's known which functions have to wait for something
const JS_CALL: &str = "\u{1}"; // goes before the name of one of your functions
const JS_WAITS: &str = "if (--$n < 0) await tick(); ";
// Browser code: a function that never waits (no ask, wait, fetch, show...) becomes a plain fast function.
// The others stay async, and so does everything that calls them.
fn settle_js(main: &str, fns: &str) -> (String, String) {
    let parts: Vec<(&str, &str)> = fns.split('\u{2}').skip(1).filter_map(|p| p.split_once('\u{3}')).collect();
    let names = |body: &str| -> Vec<String> { body.split('\u{1}').skip(1).map(|x| x.split('(').next().unwrap_or("").to_string()).collect() };
    let mut waits: HashSet<String> = parts.iter().filter(|(_, b)| b.contains("await ") || b.contains('\u{6}')).map(|(n, _)| n.to_string()).collect();
    // a function begun with `start` runs beside the others, so it has to let them have a turn
    for text in parts.iter().map(|p| p.1).chain([main]) {
        for j in text.split("$job(\u{1}").skip(1) {
            waits.insert(j.split('(').next().unwrap_or("").to_string());
        }
    }
    let calls: Vec<(&str, Vec<String>)> = parts.iter().map(|(n, b)| (*n, names(b))).collect();
    loop {
        let before = waits.len();
        for (n, c) in &calls {
            if c.iter().any(|x| waits.contains(x)) {
                waits.insert(n.to_string());
            }
        }
        if waits.len() == before {
            break;
        }
    }
    let settle = |text: &str, slow: bool| {
        let mut out = String::with_capacity(text.len());
        for (i, p) in text.split('\u{1}').enumerate() {
            if i > 0 && !out.ends_with("$job(") && waits.contains(p.split('(').next().unwrap_or("")) {
                out.push_str("await ");
            }
            out.push_str(p);
        }
        let stuck = "if (--$n < -1e9) $stuck(); ";
        out.replace('\u{5}', if slow { JS_WAITS } else { "" }).replace('\u{6}', JS_WAITS).replace('\u{7}', if slow { JS_WAITS } else { stuck })
    };
    let mut out = String::new();
    for (n, b) in &parts {
        let slow = waits.contains(*n);
        out.push_str(&format!("{}function {}{}", if slow { "async " } else { "" }, n, settle(b, slow)));
    }
    (settle(main, true), out)
}
// code that can safely be written twice: names, numbers and sums, nothing that does something
fn twice_ok(c: &str) -> bool {
    let c = c.replace("Math.floor(", "(").replace("Math.trunc(", "(").replace("thf(", "(").replace("div(", "(").replace("rem(", "(");
    let b = c.as_bytes();
    c.len() < 240
        && c.chars().all(|x| x.is_ascii_alphanumeric() || " _.$+-*/(),".contains(x))
        && !b.windows(2).any(|w| w[1] == b'(' && (w[0].is_ascii_alphanumeric() || w[0] == b'_' || w[0] == b'$'))
}
fn js_get(l: &str, i: &str, ln: usize) -> String {
    if twice_ok(l) && twice_ok(i) { format!("({l}[{i}] ?? lget({l}, {i}, {ln}))") } else { format!("lget({l}, {i}, {ln})") }
}
const PRELUDE: &str = concat!(include_str!("prelude.rs"), include_str!("prelude_text.rs"), include_str!("prelude_room.rs"), include_str!("prelude_lists.rs"));
const PRELUDE_PY: &str = include_str!("prelude_py.rs");
const PRELUDE_WIN: &str = include_str!("prelude_win.rs");
const PRELUDE_UNIX_WIN: &str = include_str!("prelude_unix_win.rs");
const PRELUDE_DRAW: &str = include_str!("prelude_draw.rs");
// the system the exe is made for: this one, or LAKEREK_TARGET=linux / mac (used to test)
fn target_windows() -> bool {
    match std::env::var("LAKEREK_TARGET").as_deref() {
        Ok("linux") | Ok("mac") => false,
        Ok("windows") => true,
        _ => cfg!(windows),
    }
}
const PRELUDE_WEB: &str = include_str!("prelude_web.rs");
const PRELUDE_NET: &str = concat!(include_str!("prelude_net.rs"), include_str!("prelude_json.rs"));
const PRELUDE_API: &str = include_str!("prelude_api.rs");
const API_DOCS: &str = include_str!("api_docs.html");
const NET_WORDS: &[&str] = &["json", "dig", "dig_all", "read_thing", "read_things", "read_csv", "csv", "fetch", "send", "request", "env", "setting", "write_log", "log_to", "args", "files", "exists", "command", "try_command", "command_worked", "command_mistake", "try_request", "answer_code", "answer_header", "human", "send_email", "open_database", "close_database", "db_add", "db_change", "db_remove", "db_read", "db_run", "db_number", "db_text", "db_begin"];
// a database, in prelude_db.rs
const DB_WORDS: &[&str] = &["open_database", "close_database", "db_add", "db_change", "db_remove", "db_read", "db_run", "db_number", "db_text", "db_begin"];
const API_WORDS: &[&str] = &["serve", "share", "refuse", "header", "html", "as_picture", "is_picture", "visit", "cookie", "give_cookie", "limit"];
// words about files, programs and servers, which a browser page isn't allowed to touch
const EXE_WORDS: &[&str] = &["env", "setting", "log_to", "args", "files", "command", "try_command", "command_worked", "command_mistake", "try_request", "answer_code", "answer_header", "lock", "unlocks", "human", "send_email", "read_bytes", "save_bytes", "make_folder", "is_folder", "move_file", "delete_file", "delete_folder", "file_age", "computer", "call_library", "open_database", "close_database", "db_add", "db_change", "db_remove", "db_read", "db_run", "db_number", "db_text", "db_begin"];
// words that need prelude_more.rs
const MORE_WORDS: &[&str] = &["read_bytes", "save_bytes", "make_folder", "is_folder", "move_file", "delete_file", "delete_folder", "file_age", "computer", "call_library", "lw_pipe_put", "lw_pipe_next", "lw_pipe_size"];
const WEB_WORDS: &[&str] = &["listen", "visitor", "method", "posted", "reply", "reply_file", "notfound"];
const WIN_WORDS: &[&str] = &["window", "color", "circle", "box", "line", "write", "show", "key", "pressed", "mousex", "mousey", "click", "rightclick", "camera", "cube"];
// 3D shapes and light. A program can use these as its own names instead.
const WIN_SOFT: &[&str] = &["ball", "block", "cone", "tube", "spin", "light", "fog", "sparks", "triangle", "camera_follow", "camera_off"];
// short game sounds:  effect "coin"
const EFFECTS: &[&str] = &["boom", "click", "coin", "hit", "jump", "laser", "lose", "pop", "win"];
// words for big games in a browser: name, what goes in (n number, t text, l list of numbers, capital = can be left out),
// what comes out (n number, t text, y yes/no, - nothing), how to write it
const GAME: &[(&str, &str, char, &str)] = &[
    ("bigscreen", "t", '-', "bigscreen \"My game\""),
    ("screenwide", "", 'n', "screenwide"),
    ("screentall", "", 'n', "screentall"),
    ("frametime", "", 'n', "frametime"),
    ("sharpness", "n", '-', "sharpness 1"),
    ("wipe", "", '-', "wipe"),
    ("see_through", "n", '-', "see_through 0.5"),
    ("letter_size", "n", '-', "letter_size 24"),
    ("letters_from", "t", '-', "letters_from \"middle\""),
    ("textwide", "t", 'n', "textwide(\"hello\")"),
    ("sprite", "lnn", 'n', "sprite(pixels, 16, 16)"),
    ("image", "tnnnn", '-', "image \"ship.png\" x y 64 64"),
    ("image_turned", "tnnnnn", '-', "image_turned \"ship.png\" x y 64 64 45"),
    ("image_frame", "tnnnnnn", '-', "image_frame \"walk.png\" 3 8 x y 64 64"),
    ("music", "tN", '-', "music \"happy\""),
    ("play_file", "tN", '-', "play_file \"boom.mp3\""),
    ("game_button", "nnnntT", 'y', "game_button(220, 200, 200, 50, \"Play\")"),
    ("every_seconds", "n", 'y', "every_seconds(2)"),
    ("shake", "n", '-', "shake 8"),
    ("float_text", "nntT", '-', "float_text x y \"+10\" \"yellow\""),
    ("stamp", "nnnnn", '-', "stamp(picture, 10, 10, 32, 32)"),
    ("tapped", "t", 'y', "tapped space"),
    ("typed", "", 't', "typed"),
    ("wheel", "", 'n', "wheel"),
    ("grab_mouse", "", '-', "grab_mouse"),
    ("free_mouse", "", '-', "free_mouse"),
    ("grabbed", "", 'y', "grabbed"),
    ("movedx", "", 'n', "movedx"),
    ("movedy", "", 'n', "movedy"),
    ("make_sound", "l", 'n', "make_sound(wave)"),
    ("play", "nNNN", '-', "play(boom)"),
    ("gpu_shader", "tt", 'n', "gpu_shader(corners, colours)"),
    ("gpu_use", "n", '-', "gpu_use shader"),
    ("gpu_give", "tnNNN", '-', "gpu_give(\"sun\", 0, 1, 0)"),
    ("gpu_matrix", "tl", '-', "gpu_matrix(\"view\", view)"),
    ("gpu_mesh", "lt", 'n', "gpu_mesh(points, \"3 3 2\")"),
    ("gpu_quads", "lt", 'n', "gpu_quads(points, \"4\")"),
    ("gpu_remesh", "nlN", '-', "gpu_remesh(mesh, points)"),
    ("gpu_draw", "n", '-', "gpu_draw mesh"),
    ("gpu_drop", "n", '-', "gpu_drop mesh"),
    ("gpu_layers", "lnn", 'n', "gpu_layers(pixels, 16, 40)"),
    ("gpu_picture", "lnn", 'n', "gpu_picture(pixels, 64, 64)"),
    ("gpu_target", "nnt", 'n', "gpu_target(2048, 2048, \"depth\")"),
    ("gpu_draw_to", "n", '-', "gpu_draw_to 0"),
    ("gpu_show", "tnn", '-', "gpu_show(\"photo\", picture, 0)"),
    ("gpu_mode", "t", '-', "gpu_mode \"glass\""),
    ("gpu_wipe", "nnn", '-', "gpu_wipe 0 0 0"),
    // websites
    ("rich", "t", 't', "rich(\"some **bold** words\")"),
    ("address_part", "t", 't', "address_part(\"id\")"),
    ("server_address", "", 't', "server_address"),
    ("go_to", "t", '-', "go_to(\"/cart.html\")"),
    ("scroll_to", "t", '-', "scroll_to(\"#prices\")"),
    ("scroll_down", "t", '-', "scroll_down(\"#messages\")"),
    ("reveal", "tt", '-', "reveal(\"h2, .card\", \"rise\")"),
    ("from_old_site", "t", 't', "from_old_site(\"cart\")"),
    ("page_progress", "t", '-', "page_progress(\".bar\")"),
    ("come_in", "tt", '-', "come_in(\"h2\", \"rise, blur\")"),
    ("press_rings", "t", '-', "press_rings(\"button\")"),
    ("lean", "t", '-', "lean(\".big-button\")"),
    ("tilt", "t", '-', "tilt(\".photo\")"),
    ("scroll_move", "ttttt", '-', "scroll_move(\".card\", \"img\", \"move 0 -6% to 0 6%\", \"top 100%\", \"bottom 0%\")"),
    ("soft_wheel", "", '-', "soft_wheel"),
    ("has_mouse", "", 'y', "has_mouse"),
    ("no_tracking", "", 'y', "no_tracking"),
    ("this_page", "", 't', "this_page"),
    ("this_site", "", 't', "this_site"),
    ("world_time", "", 't', "world_time"),
    ("mark_page", "tt", '-', "mark_page(\"mood\", \"calm\")"),
    ("browser_save", "tt", '-', "browser_save(\"colour\", \"red\")"),
    ("tab_save", "tt", '-', "tab_save(\"step\", \"2\")"),
    ("browser_load", "t", 't', "browser_load(\"colour\")"),
    ("browser_forget", "t", '-', "browser_forget(\"colour\")"),
    ("hash_parts", "", 't', "hash_parts"),
    ("hide_hash", "", '-', "hide_hash"),
    ("share_link", "tt", 't', "share_link(\"My mug\", \"https://example.com/mug\")"),
    ("can_place", "", 'y', "can_place"),
    ("place_it", "ttt", '-', "place_it(\"chair.glb\", \"chair.usdz\", \"A chair\")"),
    ("qr", "t", 't', "qr(\"https://lakerek.dev\")"),
    ("focus_on", "t", '-', "focus_on(\"#name\")"),
    ("share_it", "t", '-', "share_it \"Look at this mug!\""),
    ("print_page", "", '-', "print_page"),
    ("confirm", "t", 'y', "confirm(\"Remove it?\")"),
    ("confetti", "", '-', "confetti"),
    ("notice", "tT", '-', "notice \"Added to your cart\""),
    ("copy_text", "t", '-', "copy_text(\"HELLO10\")"),
    ("track", "tT", '-', "track(\"add_to_cart\", json(info))"),
    ("on_phone", "", 'y', "on_phone"),
    ("online", "", 'y', "online"),
    ("can_install", "", 't', "can_install"),
    ("install_it", "", '-', "install_it"),
    ("save_file", "tt", '-', "save_file(\"notes.txt\", notes)"),
    ("save_stl", "tl", '-', "save_stl(\"cube.stl\", shape)"),
    ("read_shape", "t", 'L', "read_shape(chosen_file)"),
    ("for_address", "t", 't', "for_address(\"tea & cake\")"),
    ("stand_up", "l", 'L', "stand_up(read_shape(chosen_file))"),
    ("measure_shape", "l", 'L', "measure_shape(shape)"),
    ("file_pieces", "t", 'W', "file_pieces(chosen_file)"),
    ("stl_pieces", "l", 'W', "stl_pieces(shape)"),
    ("save_pieces", "tw", '-', "save_pieces(\"boat.stl\", pieces)"),
    ("photo_dots", "tn", 'L', "photo_dots(chosen_photo, 100)"),
    ("photo_small", "tn", 'T', "photo_small(chosen_photo, 800)"),
    ("file_url", "t", 't', "file_url(chosen_photo)"),
    ("file_size", "t", 'n', "file_size(chosen_file)"),
    ("analytics", "ty", '-', "analytics(\"G-12345\", said_yes)"),
];

fn game_word(n: &str) -> Option<&'static (&'static str, &'static str, char, &'static str)> {
    GAME.iter().find(|g| g.0 == n)
}
// what a page is made of. The first five go around other lines and need an `end`.
const PAGE_BLOCKS: &[&str] = &["page", "row", "column", "card", "button", "grid", "tag", "on", "popup", "fold", "hero", "section", "menu", "footer"];
const PAGE_WORDS: &[&str] = &["title", "text", "input", "checkbox", "slider", "choose", "picture", "link", "gap", "chart", "progress", "tabs", "model", "theme", "app", "robot_check", "tagline", "set", "field", "head", "style", "drawing", "table", "textbox", "date", "photo", "stars", "rate", "slides", "countdown", "video", "pie_chart", "line_chart", "tracker", "before_after", "qr_code"];
const LOOKS: &[&str] = &["big", "small", "bold", "center"];
// ready-made looks and movements, at the end of a line of a page:   card lift glow appear
const READY: &[(&str, &str)] = &[
    ("huge", "very big words"), ("soft", "quieter words"), ("main", "in the main colour of the page"), ("badge", "a small label"),
    ("glass", "see-through, like frosted glass"), ("outline", "only an edge, with nothing inside"), ("round", "very round corners"), ("plain", "no box around it"), ("shadow", "a soft shadow under it"), ("glow", "a soft light around it, in the colour you say"),
    ("dots", "little dots behind it"), ("lines", "thin lines behind it"), ("wide", "as wide as it can be"),
    ("lift", "moves up a little under the mouse"), ("grow", "gets a little bigger under the mouse"), ("shine", "a light runs over it under the mouse"), ("tilt", "leans a little under the mouse"),
    ("appear", "comes up softly when you reach it"), ("from_left", "comes in from the left when you reach it"), ("from_right", "comes in from the right when you reach it"), ("zoom_in", "grows into its place when you reach it"), ("blur_in", "gets sharp when you reach it"), ("letters", "comes in letter by letter"),
    ("float", "floats up and down"), ("pulse", "gets bigger and smaller, like a heart"), ("spin", "turns round and round"), ("sway", "swings from side to side"),
];
fn ready(w: &str) -> bool { READY.iter().any(|r| r.0 == w) }
// these have nothing to say of their own, so every word after them is a look
fn only_has_looks(kind: &str) -> bool { matches!(kind, "row" | "column" | "card" | "grid" | "hero") }
// button "Shop" goes to "/shop"    the place of  goes
fn goes_to(t: &[Tok]) -> Option<usize> {
    if t.first()?.id() != Some("button") { return None }
    (2..t.len().saturating_sub(1)).rev().find(|k| t[*k].id() == Some("goes") && t[*k + 1].id() == Some("to"))
}
fn page_like(w: &str) -> &'static str {
    match w {
        "page" => "page \"My page\"",
        "button" => "button \"Add one\"",
        "title" => "title \"Hello\"",
        "text" => "text \"Score: {score}\"",
        "input" => "input name \"Your name\"",
        "checkbox" => "checkbox done \"Finished\"",
        "slider" => "slider size 1 100 \"Size\"",
        "choose" => "choose colour [\"red\", \"blue\"] \"Colour\"",
        "picture" => "picture \"cat.jpg\" \"A sleepy cat\"",
        "link" => "link \"Lakerek\" \"https://example.com\"",
        "chart" => "chart sales months \"Sales this year\"",
        "pie_chart" => "pie_chart sales names \"Where the money comes from\"",
        "line_chart" => "line_chart sales months \"Sales this year\"",
        "tracker" => "tracker [\"Ordered\", \"Printing\", \"Delivered\"] 2",
        "before_after" => "before_after \"plain.jpg\" \"painted.jpg\" \"A dragon, before and after paint\"",
        "qr_code" => "qr_code \"https://example.com\" \"Point your camera here\"",
        "progress" => "progress score 100 \"Next level\"",
        "textbox" => "textbox message \"Your message\"",
        "date" => "date day \"Which day?\"",
        "photo" => "photo pic \"Add a photo\"",
        "stars" => "stars 4.5 \"12 reviews\"",
        "rate" => "rate score \"How was it?\"",
        "slides" => "slides [\"mug.jpg\", \"boat.jpg\"] \"Things we made\"",
        "countdown" => "countdown \"2027-01-01\" \"The sale ends in\"",
        "video" => "video \"making.mp4\" \"How we make a mug\"",
        "fold" => "fold \"How long does it take?\"",
        "popup" => "popup show_cart \"Your cart\"",
        "table" => "table orders \"name price\"",
        "tabs" => "tabs where [\"Shop\", \"Cart\"]",
        "model" => "model \"boat.glb\" \"A little boat\"",
        "theme" => "theme \"dark\" orange",
        "app" => "app \"My app\" \"icon.png\"",
        "robot_check" => "robot_check token \"your site key\"",
        "tag" | "tagline" => "tag \"h2.big-words\" \"Hello\"",
        "on" => "on \"click\", score += 1",
        "set" => "set \"aria-expanded\" menu_open",
        "field" => "field email \"input.wide[type=email]\" \"you@example.com\"",
        "head" => "head '<meta name=\"robots\" content=\"noindex\">'",
        "style" => "style \"/look.css\"",
        "drawing" => "drawing \"icons/cart.svg\"",
        "grid" => "grid",
        "hero" => "hero center",
        "section" => "section \"What we make\"",
        "menu" => "menu \"My shop\"",
        "footer" => "footer",
        _ => "row",
    }
}
const COLOURS: &[&str] = &["red", "green", "blue", "yellow", "orange", "purple", "pink", "white", "black", "gray", "grey", "cyan", "brown", "darkgreen", "darkgray", "darkgrey", "sky", "sand"];
// shapes: how many numbers they need before the (optional) colour
fn shape_arity(n: &str) -> Option<usize> {
    match n {
        "circle" | "write" => Some(3),
        "box" | "line" => Some(4),
        "sparks" => Some(2),
        "triangle" => Some(6),
        "cube" => Some(3),
        "ball" => Some(4),
        "block" => Some(6),
        "cone" | "tube" | "roundbox" => Some(5),
        _ => None,
    }
}

// ----------------------------------------------------------------- mistakes

#[derive(Clone, Debug, Default)]
struct Diag {
    line: usize,
    msg: String,         // what is wrong, in plain English
    fix: String,         // what to do about it
    hl: Option<String>,  // the part of the line to paint red
    swap: Option<String>, // what to put in place of the red part
    instead: Option<String>, // or: the whole corrected line
    stop: bool,          // the shape of the program is broken: stop looking for more
    close: Option<(usize, String)>, // or: how many lines down an  end if  is missing
}

fn dg(line: usize, msg: impl Into<String>, fix: impl Into<String>) -> Diag {
    Diag { line, msg: msg.into(), fix: fix.into(), ..Default::default() }
}

impl Diag {
    fn hl(mut self, h: &str) -> Self {
        self.hl = Some(h.to_string());
        self
    }
    fn swap(mut self, s: &str) -> Self {
        self.swap = Some(s.to_string());
        self
    }
    fn instead(mut self, s: String) -> Self {
        self.instead = Some(s);
        self
    }
    fn stop(mut self) -> Self {
        self.stop = true;
        self
    }
}

type R<T> = Result<T, Diag>;

fn lev(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut older = prev.clone();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let c = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + c);
            // two letters the wrong way round is one mistake: pritn
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                cur[j] = cur[j].min(older[j - 2] + 1);
            }
        }
        older = std::mem::replace(&mut prev, cur);
    }
    prev[b.len()]
}

// the closest known word, if the typo is small
fn suggest<'a>(w: &str, cands: impl Iterator<Item = &'a str>) -> Option<String> {
    let n = w.chars().count();
    let first = w.chars().next();
    let mut best: Option<(usize, String)> = None;
    for c in cands {
        if c == w {
            continue;
        }
        let d = lev(w, c);
        let same = c.chars().next() == first;
        // short words are close to a lot of others, so those have to start the same
        if (d == 1 && (n > 3 || same) || d == 2 && n > 4 && (same || n > 6)) && best.as_ref().map_or(true, |b| d < b.0) {
            best = Some((d, c.to_string()));
        }
    }
    best.map(|b| b.1)
}

// ----------------------------------------------------------------- lexer

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Str(String),
    Tpl(String), // "text with {name} in it"
    Id(String),
    Sym(&'static str),
}

impl Tok {
    fn is(&self, s: &str) -> bool {
        matches!(self, Tok::Sym(x) if *x == s || (*x == "-n" && s == "-"))
    }
    fn id(&self) -> Option<&str> {
        match self {
            Tok::Id(s) => Some(s.as_str()),
            _ => None,
        }
    }
    fn show(&self) -> String {
        match self {
            Tok::Num(v) => format!("{}", v),
            Tok::Str(s) | Tok::Tpl(s) => format!("\"{}\"", s),
            Tok::Id(s) => s.clone(),
            Tok::Sym("[i") => "[".to_string(),
            Tok::Sym("-n") => "-".to_string(),
            Tok::Sym(s) => s.to_string(),
        }
    }
}

thread_local! {
    static LONG: std::cell::RefCell<Vec<String>> = std::cell::RefCell::new(Vec::new()); // text written over many lines
}
// name = """   ...lines...   """   becomes one piece of text on the first line, and the other lines are left empty
fn long_texts(raw: &[String]) -> R<Vec<String>> {
    LONG.with(|l| l.borrow_mut().clear());
    let mut out = raw.to_vec();
    let mut i = 0;
    while i < raw.len() {
        let (code, _) = split_comment(&raw[i]);
        let Some(p) = raw[i].find("\"\"\"").filter(|p| *p <= code.len() && lex(&raw[i][..*p], i + 1).is_ok()) else {
            i += 1;
            continue;
        };
        let mut body = raw[i][p + 3..].to_string();
        let mut j = i;
        while !body.contains("\"\"\"") {
            j += 1;
            let Some(l) = raw.get(j) else {
                return Err(dg(i + 1, "Some long text starts with \"\"\" but never ends.", "put \"\"\" on its own line after the text.").hl("\"\"\"").stop());
            };
            body.push('\n');
            body.push_str(l);
            out[j] = String::new();
        }
        let (text, rest) = body.split_once("\"\"\"").map(|(a, b)| (a.to_string(), b.to_string())).unwrap();
        let text = text.strip_prefix('\n').unwrap_or(&text).to_string();
        // the last line only holds the quote marks, so it isn't part of the text
        let text = match text.rfind('\n') { Some(k) if text[k..].trim().is_empty() => text[..k].to_string(), _ => text };
        let k = LONG.with(|l| { l.borrow_mut().push(text); l.borrow().len() - 1 });
        out[i] = format!("{}\u{E000}{}\u{E001}{}", &raw[i][..p], k, rest);
        i = j + 1;
    }
    Ok(out)
}

// dictionary(shake = 100)  becomes  dictionary("shake" = 100)  before anything else looks at it, so a name that is
// also a Lakerek word (shake, music, count...) is only a name there
fn names_in_dictionary(t: &mut [Tok]) {
    for i in 0..t.len() {
        if !t[i].id().map_or(false, |w| w.eq_ignore_ascii_case("dictionary")) || !t.get(i + 1).map_or(false, |x| x.is("(")) || i > 0 && t[i - 1].id() == Some("function") {
            continue;
        }
        let (mut deep, mut n, mut first, mut k) = (0, 0, true, i + 2);
        while k < t.len() {
            if first && n % 2 == 0 && t.get(k + 1).map_or(false, |x| x.is("=")) {
                let name = t[k].id().map(|w| w.to_string());
                n += (name.is_some() || matches!(t[k], Tok::Str(_))) as i32;
                if let Some(w) = name { t[k] = Tok::Str(w); }
            }
            first = false;
            if t[k].is("(") || t[k].is("[") || t[k].is("[i") || t[k].is("{") {
                deep += 1;
            } else if t[k].is(")") || t[k].is("]") || t[k].is("}") {
                deep -= 1;
                if deep < 0 { break; }
            } else if deep == 0 && t[k].is(",") {
                n += 1;
                first = true;
            }
            k += 1;
        }
    }
}

fn lex(src: &str, ln: usize) -> R<Vec<Tok>> {
    let mut t = lex_raw(src, ln)?;
    names_in_dictionary(&mut t);
    plain::said(&mut t);
    easy::phrases(&mut t);
    for x in t.iter_mut() {
        if let Tok::Tpl(s) = x {
            easy::in_text(s, ln);
        }
    }
    Ok(t)
}
// is every { on this line closed, and not the kind that other languages put around lines of code?
fn curly(c: &[char]) -> bool {
    let (mut i, mut d, mut low) = (0, 0i32, 0i32);
    let mut last = ' ';
    while i < c.len() {
        match c[i] {
            '#' => break,
            '"' | '\'' if !(c[i] == '\'' && i > 0 && c[i - 1].is_alphanumeric()) => { i = text_end(c, i + 1, &[c[i]]); last = '"' }
            '{' => { if last == ')' { return false } d += 1; last = '{' }
            '}' => { if last == '{' || last == ';' { return false } d -= 1; last = '}' }
            x if !x.is_whitespace() => last = x,
            _ => {}
        }
        low = low.min(d);
        i += 1;
    }
    d == 0 && low == 0
}
fn lex_raw(src: &str, ln: usize) -> R<Vec<Tok>> {
    let c: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut out: Vec<Tok> = Vec::new();
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch == '#' {
            break;
        }
        if ch == '\u{E000}' {
            let st = i + 1;
            while i < c.len() && c[i] != '\u{E001}' {
                i += 1;
            }
            let k: usize = c[st..i].iter().collect::<String>().parse().unwrap_or(0);
            out.push(Tok::Str(LONG.with(|l| l.borrow().get(k).cloned().unwrap_or_default())));
            i += 1;
            continue;
        }
        if ch.is_ascii_digit() || (ch == '.' && i + 1 < c.len() && c[i + 1].is_ascii_digit()) {
            let st = i;
            let base = match (ch, c.get(i + 1)) { ('0', Some('x' | 'X')) => 16, ('0', Some('b' | 'B')) => 2, _ => 0 };
            if base > 0 && c.get(i + 2).map_or(false, |x| x.is_digit(base)) {
                i += 2;
                while i < c.len() && (c[i].is_digit(base) || c[i] == '_') {
                    i += 1;
                }
                let s: String = c[st + 2..i].iter().filter(|x| **x != '_').collect();
                out.push(Tok::Num(u64::from_str_radix(&s, base).map(|v| v as f64).map_err(|_| dg(ln, format!("`{}` is too big a number.", s), "use fewer digits.").hl(&s))?));
                continue;
            }
            // 3.14.round(1): that last dot isn't part of the number
            while i < c.len() && (c[i].is_ascii_digit() || (c[i] == '.' && !c.get(i + 1).map_or(false, |x| x.is_alphabetic())) || c[i] == '_') {
                i += 1;
            }
            // 1.5e3 is 1500
            let sign = matches!(c.get(i + 1), Some('-' | '+')) as usize;
            if matches!(c.get(i), Some('e' | 'E')) && c.get(i + 1 + sign).map_or(false, |x| x.is_ascii_digit()) {
                i += 1 + sign;
                while i < c.len() && c[i].is_ascii_digit() {
                    i += 1;
                }
            }
            let s: String = c[st..i].iter().collect();
            let v = s.replace('_', "").parse::<f64>().map_err(|_| {
                dg(ln, format!("`{}` isn't a number I can read.", s), "write numbers like 42 or 3.5 (only one dot).").hl(&s)
            })?;
            if !v.is_finite() { return Err(dg(ln, format!("`{}` is too big a number.", s), "the biggest one a computer can count with is about 1.8e308.").hl(&s)); }
            out.push(Tok::Num(v));
            continue;
        }
        if ch.is_alphabetic() || ch == '_' {
            let st = i;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            let word: String = c[st..i].iter().collect();
            // `int.input` is one word: ask for a whole number
            if word.eq_ignore_ascii_case("int") && c[i..].iter().take(6).collect::<String>().eq_ignore_ascii_case(".input") && !c.get(i + 6).map_or(false, |x| x.is_alphanumeric() || *x == '_') {
                i += 6;
                out.push(Tok::Id("int.input".to_string()));
                continue;
            }
            // Python names keep their capital letters (after a dot, or on an import line)
            let keep = matches!(out.last(), Some(Tok::Sym("."))) || out.first().and_then(|t| t.id()) == Some("import");
            out.push(Tok::Id(if keep { word } else { word.to_lowercase() }));
            continue;
        }
        // if x isn't 5
        if matches!(ch, '\'' | '’') && c.get(i + 1) == Some(&'t') && !c.get(i + 2).map_or(false, |x| x.is_alphanumeric()) && i > 0 && c[i - 1] == 'n' && matches!(out.last().and_then(|t| t.id()), Some("isn" | "doesn")) {
            let was = out.pop();
            out.extend([Tok::Id(if was.as_ref().and_then(|t| t.id()) == Some("doesn") { "does" } else { "is" }.into()), Tok::Id("not".into())]);
            i += 2;
            continue;
        }
        if matches!(ch, '"' | '\'' | '“' | '”' | '‘' | '’') {
            let close = closers(ch, &c[i + 1..]);
            let q = if matches!(ch, '"' | '“' | '”') { '"' } else { '\'' };
            let st = i;
            i += 1;
            i = text_end(&c, i, close);
            if i >= c.len() {
                let rest: String = c[st..].iter().collect();
                return Err(dg(ln, "Some text starts with a quote mark but never ends.", format!("add a closing {} at the end of the text.", q))
                    .hl(&rest)
                    .instead({
                        let mut fixed = format!("{}{}", src.trim_end(), q);
                        let open = fixed.matches('(').count().saturating_sub(fixed.matches(')').count());
                        fixed.push_str(&")".repeat(open));
                        fixed
                    }));
            }
            let text = new_lines(c[st + 1..i].iter().collect());
            out.push(if q == '"' && text.contains('{') && text.contains('}') { Tok::Tpl(text) } else { Tok::Str(text) });
            i += 1;
            continue;
        }
        let two: String = c[i..(i + 2).min(c.len())].iter().collect();
        if two == "=>" || two == "=<" {
            let good = if two == "=>" { ">=" } else { "<=" };
            // (x => x * 2)  is a small function in other languages
            let was = c[..i].iter().collect::<String>();
            let was = was.trim_end();
            let word = was.trim_end_matches(|x: char| x.is_alphanumeric() || x == '_');
            let inputs = was.strip_suffix(')').and_then(|w| w.rsplit_once('(')).map_or(false, |w| w.1.chars().all(|x| x.is_alphanumeric() || "_, ".contains(x)));
            if two == "=>" && (inputs || word.len() < was.len() && word.trim_end().ends_with(['(', ','])) {
                return Err(dg(ln, "Lakerek has no functions written with `=>`.", "make a function on a line of its own, like: function double n = n * 2   or, for a list, use  each,  only  or  a loop.").hl("=>"));
            }
            return Err(dg(ln, format!("`{}` is written the other way round.", two), format!("write {} instead.", good)).hl(&two).swap(good));
        }
        if let Some(s) = ["<=", ">=", "==", "!=", "**", "//"].iter().find(|s| **s == two) {
            if *s == "//" && (out.is_empty() || src.contains("://")) {
                return Err(dg(ln, "Notes in Lakerek start with `#`.", "write # instead of //").hl("//").swap("#"));
            }
            out.push(Tok::Sym(s));
            i += 2;
            continue;
        }
        // in  ball 2 -1 5 1  the -1 is a number of its own
        if ch == '-' && i > 0 && c[i - 1] == ' ' && c.get(i + 1).map_or(false, |x| !x.is_whitespace()) {
            out.push(Tok::Sym("-n"));
            i += 1;
            continue;
        }
        // names[2] is one thing out of a list, but  [2]  on its own is a new list
        if ch == '[' {
            let close = i > 0 && (c[i - 1].is_alphanumeric() || matches!(c[i - 1], '_' | ']' | ')' | '}' | '"' | '\''));
            out.push(Tok::Sym(if close { "[i" } else { "[" }));
            i += 1;
            continue;
        }
        // { } does what ( ) does, when each one is closed on the same line
        if matches!(ch, '{' | '}') && curly(&c) {
            out.push(Tok::Sym(if ch == '{' { "(" } else { ")" }));
            i += 1;
            continue;
        }
        if let Some(s) = ["<", ">", "=", "+", "-", "*", "/", "%", "(", ")", "]", ",", "."].iter().find(|s| s.starts_with(ch)) {
            out.push(Tok::Sym(s));
            i += 1;
            continue;
        }
        let cs = ch.to_string();
        let d = match ch {
            ':' => dg(ln, "Lakerek doesn't use `:`.", "delete it. The lines underneath already belong to this line.").swap(""),
            '{' | '}' => dg(ln, "Lakerek doesn't use { }.", "delete it. Blocks finish with end if, end loop or end function.").swap(""),
            ';' => dg(ln, "Lakerek doesn't need `;`.", "delete it. Each line is already its own instruction.").swap(""),
            '\\' => dg(ln, "Lakerek doesn't use `\\`.", "to have quote marks inside text, put single quotes around it, like: 'she said \"hi\"'"),
            '&' => dg(ln, "Lakerek writes `&` as a word.", "write `and` instead.").swap("and"),
            '|' => dg(ln, "Lakerek writes `|` as a word.", "write `or` instead.").swap("or"),
            '!' => dg(ln, "Lakerek writes `!` as a word.", "write `not` instead.").swap("not "),
            _ => dg(ln, format!("I don't know what `{}` means.", ch), "delete it, or check this line for a typo."),
        };
        return Err(d.hl(&cs));
    }
    Ok(out)
}

// ----------------------------------------------------------------- syntax tree

#[derive(Clone, Debug)]
enum Expr {
    Num(f64),
    Str(String),
    Bool(bool),
    Var(String),
    Bin(&'static str, Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    Call(String, Vec<Expr>),
    Dot(Box<Expr>, String, Option<Vec<Expr>>), // python: thing.name or thing.name(...)
    Index(Box<Expr>, Box<Expr>),                // names 2  -> the 2nd thing in names
    Quant(bool, Box<Expr>, Box<Expr>),          // every nums, item > 0   (true) / some nums, item > 0   (false)
    Each(bool, Box<Expr>, Box<Expr>),           // only(nums, item > 0)   (true) / each(nums, item * 2)   (false)
}

#[derive(Clone, Debug)]
enum S {
    Assign(String, Expr),
    Do(Expr),
    If(Vec<(usize, Expr, Vec<St>)>, Option<Vec<St>>),
    Loop(Option<Expr>, Vec<St>),
    Break(Option<Expr>),
    Skip(Option<Expr>), // skip if x < 0: go on to the next round
    Return(Option<Expr>),
    Import(String, String), // module, name to use
    Add(Expr, String),
    Remove(Expr, String),
    SetItem(String, Expr, Expr),
    SetField(String, String, Expr), // p.health = 90
    Put(Expr, Expr),                // grid[2][3] = 5   /   hero.bag[1].name = "sword"
    AddAt(Expr, Expr, bool),        // add x to hero.bag  (true)   /   remove x from grid[2]  (false)
    SortBy(Expr, Expr, bool),       // sort players by item.score   (true: the biggest first)
    Span(String, bool),             // the older way to count: the name for this round's number, and if it goes down
    Name(String),                   // loop players as p: the name for this loop's thing, first line of its body
    Live(String, Expr),             // live scores = []: one value shared by every open page
    Leave(Expr, Expr),              // remove me from players when i leave
    Try(Vec<St>, Vec<St>),          // try ... if it fails ... end try
    Pause,                          // stop and show every variable
    Start(Expr),                    // start f x: run a function in the background
    WaitAll,                        // wait for all: until every started function is done
    Expect(Expr),                   // expect total = 10  (inside a test)
    Needs(Expr),                    // import "proof": what a function's inputs must be like
    Promise(Expr),                  // what's always true about its answer
    Always(Expr),                   // what's true at the start of every round of a loop
    Prove(Expr),                    // what's always true right here
    Shrinks(Expr),                  // what gets smaller, so it has to stop
    Ui(Ui, Vec<St>),                // page, row, button, text...
}

// one line of a page
#[derive(Clone, Debug)]
struct Ui {
    kind: &'static str,
    args: Vec<Expr>,
    look: Vec<String>,    // colours, big, small, bold, center
    bind: Option<String>, // the variable an input box changes
    place: Option<Expr>,  // or the part of a thing or a list:  checkbox job.done "Done"
}

#[derive(Clone, Debug)]
struct St {
    line: usize,
    s: S,
}

#[derive(Clone)]
struct Func {
    name: String,
    params: Vec<String>,
    locals: Vec<String>, // made inside the function and not used by the main program: each call gets its own
    body: Vec<St>,
    one: Option<Expr>,
    line: usize,
}

const BUILTINS: &[(&str, i32, &str)] = &[
    ("print", -1, "print(\"hello\")"),
    ("together", 2, "together(square, numbers)"),
    ("ask", 1, "ask(\"ur name? \")"),
    ("input", 1, "input(\"ur name? \")"),
    ("int.input", 1, "int.input(\"age? \")"),
    ("number", 1, "number(\"42\")"),
    ("text", 1, "text(5)"),
    ("random", 2, "random(1, 10)"),
    ("round", 1, "round(2.5)"),
    ("sqrt", 1, "sqrt(16)"),
    ("abs", 1, "abs(-3)"),
    ("length", 1, "length(\"hello\")"),
    ("wait", 1, "wait(1)"),
    ("list", -1, "list(\"Sam\", \"Alex\")"),
    ("pick", 1, "pick(names)"),
    ("save", 2, "save(\"score.txt\", 120)"),
    ("load", 1, "load(\"score.txt\")"),
    ("clear", 0, "clear"),
    ("beep", 0, "beep"),
    ("sound", 2, "sound(440, 0.5)"),
    ("red", 1, "red(\"game over\")"),
    ("green", 1, "green(\"u win\")"),
    ("blue", 1, "blue(\"hi\")"),
    ("yellow", 1, "yellow(\"hi\")"),
    ("purple", 1, "purple(\"hi\")"),
    ("cyan", 1, "cyan(\"hi\")"),
    ("window", 2, "window(400, 300)"),
    ("color", 1, "color(\"red\")"),
    ("circle", 3, "circle(200, 150, 20)"),
    ("box", 4, "box(10, 10, 50, 30)"),
    ("line", 4, "line(0, 0, 100, 100)"),
    ("write", 3, "write(10, 10, \"score: 5\")"),
    ("show", 0, "show"),
    ("key", 1, "key(\"right\")"),
    ("pressed", 1, "pressed left"),
    ("mousex", 0, "mousex"),
    ("mousey", 0, "mousey"),
    ("click", 0, "click"),
    ("rightclick", 0, "rightclick"),
    ("floor", 1, "floor(2.7)"),
    ("sin", 1, "sin(30)"),
    ("cos", 1, "cos(60)"),
    ("camera", 5, "camera x y z turn look"),
    ("cube", 3, "cube 1 2 3 green"),
    ("now", 0, "now"),
    ("append", 2, "append(\"log.txt\", \"hello\")"),
    ("readlines", 1, "readlines(\"log.txt\")"),
    ("split", 2, "split(\"a,b\", \",\")"),
    ("replace", 3, "replace(\"hi\", \"h\", \"H\")"),
    ("safe", 1, "safe(name)"),
    ("isnumber", 1, "isnumber(\"42\")"),
    ("listen", 1, "listen(8080)"),
    ("visitor", 0, "visitor"),
    ("method", 0, "method"),
    ("posted", 1, "posted(\"email\")"),
    ("reply", 1, "reply(\"hello\")"),
    ("reply_file", 1, "reply_file(\"public/index.html\")"),
    ("notfound", 0, "notfound"),
    ("dictionary", -1, "dictionary(\"Sam\", 16, \"Alex\", 15)"),
    ("keys", 1, "keys(ages)"),
    ("part", 3, "part(\"hello\", 1, 4)"),
    ("sort", 1, "sort(names)"),
    ("reverse", 1, "reverse(names)"),
    ("join", 2, "join(names, \", \")"),
];
// newer built-in words. If a program already uses one as its own name, its own name wins.
const SOFT: &[(&str, i32, &str)] = &[
    ("read_things", 2, "read_things(cake, load(\"cakes.txt\"))"),
    ("read_thing", 2, "read_thing(cake, text)"),
    ("read_csv", 2, "read_csv(cake, load(\"cakes.csv\"))"),
    ("csv", 1, "csv(cakes)"),
    ("min", 2, "min(a, b)"),
    ("max", 2, "max(a, b)"),
    ("power", 2, "power(2, 10)"),
    ("ceiling", 1, "ceiling(2.1)"),
    // only used by the easy words
    ("lw_math", 2, ""),
    ("lw_code", 1, ""),
    ("lw_char", 1, ""),
    ("lw_bytes", 1, ""),
    ("lw_empty", 1, ""),
    ("lw_unbytes", 1, ""),
    ("upper", 1, "upper(name)"),
    ("lower", 1, "lower(name)"),
    ("trim", 1, "trim(answer)"),
    ("find", 2, "find(names, \"Sam\")"),
    ("seconds", 0, "seconds"),
    ("sum", 1, "sum(scores)"),
    ("average", 1, "average(scores)"),
    ("biggest", 1, "biggest(scores)"),
    ("smallest", 1, "smallest(scores)"),
    ("unique", 1, "unique(names)"),
    ("shuffle", 1, "shuffle(cards)"),
    ("only", 2, "only(scores, item > 50)"),
    ("each", 2, "each(scores, item * 2)"),
    ("first_where", 2, "first_where(players, item.name = \"Sam\")"),
    ("place_where", 2, "place_where(players, item.name = \"Sam\")"),
    ("every", 2, "every(scores, item > 0)"),
    ("some", 2, "some(scores, item > 90)"),
    ("take", 2, "take(cards, 0)"),
    ("insert", 3, "insert(names, 0, \"Sam\")"),
    ("copy", 1, "copy(names)"),
    ("grid", 3, "grid(8, 8, 0)"),
    ("tan", 1, "tan(45)"),
    ("code", 1, "code(\"A\")"),
    ("letter", 1, "letter(65)"),
    ("people", 0, "people"),
    ("quit", -1, "quit"),
    ("fail", -1, "fail(\"there's no money left\")"),
    ("problem_kind", 0, "problem_kind"),
    ("changed", 1, "if changed(score), sound(600, 0.1)"),
    ("seed", 1, "seed(5)"),
    ("lw_show", 2, ""),
    ("lw_pull", 2, ""),
    ("lw_put", 3, ""),
    ("lw_pipe_put", 2, ""),
    ("lw_pipe_next", 1, ""),
    ("lw_pipe_size", 1, ""),
    ("read_bytes", 1, "read_bytes(\"photo.png\")"),
    ("save_bytes", 2, "save_bytes(\"new.bin\", [72, 105])"),
    ("make_folder", 1, "make_folder(\"photos/2026\")"),
    ("delete_folder", 1, "delete_folder(\"photos/2026\")"),
    ("is_folder", 1, "is_folder(\"photos\")"),
    ("move_file", 2, "move_file(\"a.txt\", \"old/a.txt\")"),
    ("delete_file", 1, "delete_file(\"old.txt\")"),
    ("file_age", 1, "file_age(\"notes.txt\")"),
    ("computer", 1, "computer(\"cores\")"),
    ("open_database", 1, "open_database(\"shop.db\")"),
    ("close_database", 0, "close_database"),
    ("db_add", 1, "db_add(order(0, \"Sam\", 350))"),
    ("db_change", 1, "db_change(my_order)"),
    ("db_remove", 1, "db_remove(my_order)"),
    ("db_read", -1, "big = db_read(order, \"where total > ?\", 100)"),
    ("db_run", -1, "db_run(\"update orders set done = 1 where id = ?\", 7)"),
    ("db_number", -1, "db_number(\"select count(*) from orders\")"),
    ("db_text", -1, "db_text(\"select name from orders where id = ?\", 7)"),
    ("db_begin", 0, "all or nothing"),
    ("db_keep", 0, "end all"),
    ("db_undo", 0, "end all"),
    ("call_library", -1, "call_library(\"user32.dll\", \"GetSystemMetrics\", 0)"),
    ("fill", 2, "fill(100, 0)"),
    ("clamp", 3, "clamp(health, 0, 100)"),
    ("mix", 3, "mix(10, 20, 0.5)"),
    ("angle", 2, "angle(across, up)"),
    ("clock", 0, "clock"),
    ("today", 0, "today"),
    ("timenow", 0, "timenow"),
    ("say", 1, "say(\"hello\")"),
    ("secret", 1, "secret(12)"),
    ("hash", 1, "hash(\"hello\")"),
    ("seal", 2, "seal(message, key)"),
    ("sealed", 3, "sealed(message, key, mark)"),
    ("lock", 1, "lock(password)"),
    ("unlocks", 2, "unlocks(password, locked)"),
    ("stretch", 2, "stretch(password, email)"),
    ("roundbox", 5, "roundbox 10 10 200 80 12 blue"),
    ("starts", 2, "starts(name, \"S\")"),
    ("ends", 2, "ends(file, \".png\")"),
    ("ball", 4, "ball 0 1 5 1 red"),
    ("block", 6, "block 0 0 5 2 1 1 blue"),
    ("cone", 5, "cone 0 0 5 1 2 green"),
    ("tube", 5, "tube 0 0 5 1 2 yellow"),
    ("sparks", 2, "sparks x y orange"),
    ("triangle", 6, "triangle 50 10 20 60 80 60 green"),
    ("camera_follow", 2, "camera_follow hero.x hero.y"),
    ("camera_off", 0, "camera_off"),
    ("effect", 1, "effect \"coin\""),
    ("spin", 2, "spin 45 0"),
    ("light", 3, "light 3 8 0"),
    ("fog", 2, "fog 20 80"),
    ("json", 1, "json(names)"),
    ("dig", 2, "dig(answer, \"player.name\")"),
    ("dig_all", 2, "dig_all(answer, \"players.name\")"),
    ("fetch", 1, "fetch(\"https://example.com\")"),
    ("send", 2, "send(\"https://example.com/scores\", score)"),
    ("request", 4, "request(\"PATCH\", \"https://example.com/things/5\", json(thing), dictionary(\"apikey\", key))"),
    ("env", 1, "env(\"PATH\")"),
    ("setting", -1, "setting(\"PORT\", \"8080\")"),
    ("write_log", 2, "write_log(\"info\", \"started\")"),
    ("log_to", 1, "log_to(\"shop.log\")"),
    ("args", 0, "args"),
    ("files", 1, "files(\"photos\")"),
    ("exists", 1, "exists(\"score.txt\")"),
    ("command", 1, "command(\"git status\")"),
    ("try_command", -1, "try_command(\"git push\")"),
    ("command_worked", 0, "command_worked"),
    ("command_mistake", 0, "command_mistake"),
    ("try_request", 4, "try_request(\"GET\", \"https://example.com\", \"\", dictionary(\"accept\", \"text/html\"))"),
    ("answer_code", 0, "answer_code"),
    ("answer_header", 1, "answer_header(\"content-type\")"),
    ("human", 1, "human(token)"),
    ("send_email", 3, "send_email \"sam@example.com\", \"Hello\", \"It's ready!\""),
    ("serve", -1, "serve 8080"),
    ("share", -1, "share \"public\""),
    ("refuse", 2, "refuse 404 \"No such player\""),
    ("header", 1, "header(\"Authorization\")"),
    ("html", 1, "html(\"<h1>Hi</h1>\")"),
    ("as_picture", 1, "as_picture(load(\"cat.txt\"))"),
    ("is_picture", 1, "is_picture(words)"),
    ("cookie", 1, "cookie(\"visit\")"),
    ("give_cookie", 3, "give_cookie \"visit\", key, 30"),
    ("limit", -1, "limit 5, 60"),
    ("visit", -1, "visit(\"/hello/Sam\")"),
];

// when get "/players/{id}"  ...  end when
#[derive(Clone)]
struct RouteDef {
    func: String,
    method: String,
    path: String,
    kinds: Vec<Option<String>>, // what you said each input is: number, text, yesno, list, or a thing
    in_path: usize,             // the first few inputs come from the address
    line: usize,
}
// turns a `when` line into a function line, and remembers the route
fn route_line(ln: usize, t: &[Tok], n: usize, things: &HashSet<String>) -> R<(Vec<Tok>, RouteDef)> {
    let like = "like: when get \"/hello/{name}\"";
    let method = match t.get(1).and_then(|x| x.id()) {
        Some(m) if ["get", "post", "put", "patch", "delete"].contains(&m) => m.to_string(),
        _ => return Err(dg(ln, "After `when`, write how it's asked: get, post, put, patch or delete.", like).hl("when").stop()),
    };
    let path = match t.get(2) {
        Some(Tok::Str(p)) | Some(Tok::Tpl(p)) => p.clone(),
        _ => return Err(dg(ln, format!("Write the address in quotes after `{}`.", method), like).hl(&method).stop()),
    };
    let mut inside = false;
    let odd = path.chars().any(|c| {
        inside = c == '{' || (inside && c != '}');
        matches!(c, '?' | '#' | '\\' | '"') || (c == ' ' && !inside)
    });
    if !path.starts_with('/') || odd {
        return Err(dg(ln, format!("\"{}\" can't be an address.", path), "it starts with / and has no spaces, like: \"/players/{id}\"").hl(&path).stop());
    }
    let mut names: Vec<String> = Vec::new();
    let mut kinds = Vec::new();
    let is_kind = |k: &str| ["number", "text", "yesno", "list"].contains(&k) || things.contains(k);
    let mut clean = Vec::new();
    for part in path.split('/').skip(1) {
        if !part.contains(['{', '}']) {
            clean.push(part.to_string());
            continue;
        }
        let inner = part.strip_prefix('{').and_then(|x| x.strip_suffix('}')).map(|x| x.split_whitespace().map(|w| w.to_lowercase()).collect::<Vec<_>>());
        let good = |n: &str| !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_') && !n.chars().next().unwrap().is_ascii_digit();
        let (k, n) = match inner.as_deref() {
            Some([n]) if good(n) => (None, n.clone()),
            Some([k, n]) if is_kind(k) && good(n) => (Some(k.clone()), n.clone()),
            _ => return Err(dg(ln, format!("I don't understand `{}` in the address.", part), "put one name in the { }, like: \"/players/{id}\"  or  \"/players/{number id}\"").hl(part).stop()),
        };
        if names::bone(&n) {
            return Err(dg(ln, format!("`{}` is one of the words Lakerek is built from, so it can't be an input name.", n), format!("pick another name, like: my_{}", n)).hl(&n).stop());
        }
        clean.push(format!("{{{}}}", n));
        names.push(if reserved(&n) { format!("{}{}0b", n, MARK) } else { n });
        kinds.push(k);
    }
    let in_path = names.len();
    let mut k = 3;
    while k < t.len() {
        if t[k].is(",") || (t[k].is("=") && k + 1 == t.len()) {
            k += 1;
            continue;
        }
        let Some(w) = t[k].id() else {
            return Err(dg(ln, format!("I didn't expect `{}` here.", t[k].show()), "after the address, write the names of what gets sent, like: when post \"/players\" name, number health").hl(&t[k].show()).stop());
        };
        match t.get(k + 1).and_then(|x| x.id()) {
            Some(n) if is_kind(w) => {
                kinds.push(Some(w.to_string()));
                names.push(n.to_string());
                k += 2;
            }
            _ => {
                // when post "/players" player   -> one player, called player? it needs a name of its own
                if things.contains(w) {
                    return Err(dg(ln, format!("Give this {} a name too.", w), format!("like: when {} \"{}\" {} p", method, path, w)).hl(w).stop());
                }
                kinds.push(None);
                names.push(w.to_string());
                k += 1;
            }
        }
    }
    if let Some(n) = names.iter().enumerate().find(|(i, n)| names[..*i].contains(n)).map(|x| x.1) {
        return Err(dg(ln, format!("`{}` is written twice.", n), "give each input its own name.").hl(n).stop());
    }
    let func = format!("when_{}", n);
    let mut f = vec![Tok::Id("function".into()), Tok::Id(func.clone())];
    f.extend(names.into_iter().map(Tok::Id));
    f.push(Tok::Sym("="));
    Ok((f, RouteDef { func, method: method.to_uppercase(), path: format!("/{}", clean.join("/")), kinds, in_path, line: ln }))
}
// is this value used like a number somewhere?
fn used_as_number(c: &C, mine: &HashMap<String, Ty>, bodies: &[&[St]], is: &dyn Fn(&Expr) -> bool) -> Option<Ty> {
    let mut found = None;
    for b in bodies {
        prove::walk_b(b, &mut |st| if let S::Loop(Some(e), _) = &st.s { if is(e) { found.get_or_insert(Ty::Num); } }, &mut |_, _| {});
        prove::walk_b(b, &mut |_| {}, &mut |e, _| {
            let t = match e {
                Expr::Bin("-" | "*" | "/" | "%" | "<" | ">" | "<=" | ">=", a, b) if is(a) || is(b) => Some(Ty::Num),
                Expr::Bin("+" | "==" | "!=", a, b) => {
                    let other = if is(a) { b } else if is(b) { a } else { return };
                    match &**other {
                        Expr::Num(_) => Some(Ty::Num),
                        Expr::Bool(_) => Some(Ty::Bool),
                        Expr::Str(_) => Some(Ty::Text),
                        Expr::Var(v) => mine.get(v).or_else(|| c.vars.get(v)).copied(),
                        Expr::Dot(_, part, _) => c.things.iter().enumerate().find_map(|(i, t)| t.1.iter().position(|p| *p == part.to_lowercase()).and_then(|k| c.tf[i][k])),
                        _ => None,
                    }
                }
                Expr::Index(_, i) if is(i) => Some(Ty::Num),
                Expr::Not(a) if is(a) => Some(Ty::Bool),
                Expr::Neg(a) if is(a) => Some(Ty::Num),
                Expr::Bin("and" | "or", a, b) if is(a) || is(b) => Some(Ty::Bool),
                Expr::Call(n, a) => match a.iter().position(|x| is(x)) {
                    Some(_) if ["round", "sqrt", "abs", "floor", "ceiling", "min", "max", "power", "random", "wait", "sin", "cos", "whole"].contains(&n.as_str()) => Some(Ty::Num),
                    Some(k) => c.fp.get(n).and_then(|f| f.get(k).copied().flatten()).or_else(|| c.things.iter().position(|t| t.0 == *n).and_then(|t| c.tf[t].get(k).copied().flatten())),
                    None => None,
                },
                _ => None,
            };
            if let Some(t) = t {
                found.get_or_insert(t);
            }
        });
    }
    found
}
// inputs of `when` blocks, and the parts of things that only ever come from outside
fn guess_routes(c: &mut C, routes: &[RouteDef], defs: &[Func], top: &[St]) {
    let mut set: Vec<(String, usize, Ty)> = Vec::new();
    let mut parts: Vec<(usize, usize, Ty)> = Vec::new();
    for r in routes {
        let Some(f) = defs.iter().find(|f| f.name == r.func) else { continue };
        let mine: HashMap<String, Ty> = f.params.iter().chain(&f.locals).zip(&c.fp[&f.name]).filter_map(|(n, t)| t.map(|t| (n.clone(), t))).collect();
        for (i, p) in f.params.iter().enumerate() {
            match c.fp[&f.name][i] {
                None => {
                    let t = used_as_number(c, &mine, &[&f.body], &|e| matches!(e, Expr::Var(n) if n == p)).filter(|t| !matches!(t, Ty::Unit | Ty::Py)).unwrap_or(Ty::Text);
                    set.push((f.name.clone(), i, t));
                }
                Some(Ty::List(E::Unknown)) => {
                    let sum = format!("{:?}", f.body);
                    let num = ["\"*\", Var(\"item\")", "\"+\", Var(\"item\"), Num", "\"-\", Var(\"item\")", "\">\", Var(\"item\")", "\"<\", Var(\"item\")", "\"/\", Var(\"item\")", "\"-\", Index(Var(", "\"*\", Index(Var("].iter().any(|k| sum.contains(k))
                        || used_as_number(c, &mine, &[&f.body], &|e| matches!(e, Expr::Var(n) if n == "item")) == Some(Ty::Num);
                    set.push((f.name.clone(), i, Ty::List(if num { E::Num } else { E::Text })));
                }
                Some(Ty::Thing(ti)) => {
                    for (k, part) in c.things[ti as usize].1.iter().enumerate() {
                        if c.tf[ti as usize][k].is_none() {
                            let bodies: Vec<&[St]> = defs.iter().map(|d| &d.body[..]).chain([top]).collect();
                            let t = used_as_number(c, &mine, &bodies, &|e| matches!(e, Expr::Dot(_, q, None) if q.to_lowercase() == *part)).filter(|t| !matches!(t, Ty::Unit | Ty::Py)).unwrap_or(Ty::Text);
                            parts.push((ti as usize, k, t));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    c.changed |= !set.is_empty() || !parts.is_empty();
    for (f, i, t) in set {
        c.fp.get_mut(&f).unwrap()[i] = Some(t);
    }
    for (t, k, ty) in parts {
        c.tf[t][k] = Some(ty);
    }
}
fn jstr(s: &str) -> String {
    let mut o = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push(' '),
            c => o.push(c),
        }
    }
    o + "\""
}
// a kind of value for the docs page: (JSON schema, example)
fn schema(c: &C, t: Ty, depth: u32) -> (String, String) {
    match t {
        Ty::Num => ("{\"type\":\"number\",\"description\":\"a number\"}".into(), "1".into()),
        Ty::Bool => ("{\"type\":\"boolean\",\"description\":\"true or false\"}".into(), "true".into()),
        Ty::List(e) => {
            let (s, x) = schema(c, elem(e), depth + 1);
            (format!("{{\"type\":\"array\",\"description\":\"a list\",\"items\":{}}}", s), format!("[{}]", x))
        }
        Ty::Dict(e) => {
            let (s, x) = schema(c, elem(e), depth + 1);
            (format!("{{\"type\":\"object\",\"description\":\"a dictionary\",\"additionalProperties\":{}}}", s), format!("{{\"a\":{}}}", x))
        }
        Ty::Thing(i) if depth < 5 => {
            let ps: Vec<(String, (String, String))> = c.things[i as usize].1.iter().zip(&c.tf[i as usize]).map(|(p, t)| (p.clone(), schema(c, t.unwrap_or(Ty::Text), depth + 1))).collect();
            (
                format!("{{\"type\":\"object\",\"title\":{},\"properties\":{{{}}},\"required\":[{}]}}", jstr(plain(&c.things[i as usize].0)), ps.iter().map(|(p, s)| format!("{}:{}", jstr(p), s.0)).collect::<Vec<_>>().join(","), ps.iter().filter(|p| !(c.said.contains(&format!("thing {}", plain(&c.things[i as usize].0))) && sugar::ready(plain(&c.things[i as usize].0), &p.0).is_some())).map(|p| jstr(&p.0)).collect::<Vec<_>>().join(",")),
                format!("{{{}}}", ps.iter().map(|(p, s)| format!("{}:{}", jstr(p), s.1)).collect::<Vec<_>>().join(",")),
            )
        }
        Ty::Thing(_) => ("{\"type\":\"object\"}".into(), "{}".into()),
        _ => ("{\"type\":\"string\",\"description\":\"text\"}".into(), "\"text\"".into()),
    }
}
// one input that isn't a plain value is the whole message; otherwise inputs are its parts
fn whole_body(r: &RouteDef, tys: &[Ty]) -> bool {
    tys.len() == r.in_path + 1 && matches!(tys[r.in_path], Ty::Thing(_) | Ty::List(_) | Ty::Dict(_))
}
// the code that connects each `when` block to the server, and the docs
fn api_code(c: &C, routes: &[RouteDef], raw: &[String], a: &work::Alone) -> String { api_parts(c, routes, raw, Some(a)).0 }
// the server's code, the same list for the cloud, and what the docs page reads
fn api_parts(c: &C, routes: &[RouteDef], raw: &[String], a: Option<&work::Alone>) -> (String, String, String) {
    let mut out = String::new();
    let mut jtable = String::new();
    let mut table = String::new();
    let mut paths: Vec<(String, Vec<String>)> = Vec::new();
    for r in routes {
        let names = &c.fnames[&r.func];
        let tys: Vec<Ty> = c.fp[&r.func][..names.len()].iter().map(|t| t.unwrap()).collect();
        let whole = whole_body(r, &tys);
        let mut lets = String::new();
        let mut give = String::new();
        for (i, (n, t)) in names.iter().zip(&tys).enumerate() {
            lets.push_str(&format!("let a{}: {} = q.{}({:?})?;\n", i, rty(*t), if whole && i == r.in_path { "all" } else { "get" }, no_marks(n)));
            give.push_str(&format!(", a{}", i));
        }
        let kind = if c.contracts.contains(&r.func) { "c" } else { "f" };
        let ret = c.fr[&r.func].unwrap_or(Ty::Unit);
        let gets: String = names.iter().zip(&tys).enumerate().map(|(i, (n, t))| format!("q({:?}, {}, {}), ", no_marks(n), cloud::kind_of(*t), whole && i == r.in_path)).collect();
        jtable.push_str(&format!("  {{ method: {:?}, path: {:?}, text: {}, run: async q => await {}_{}({}) }},\n", r.method, r.path, ret == Ty::Text, kind, rid(&r.func), gets));
        let end = match ret {
            Ty::Unit => format!("{}_{}(g{});\nOk(Out {{ code: 200, kind: \"application/json; charset=utf-8\".into(), body: b\"{{\\\"ok\\\":true}}\".to_vec() }})", kind, rid(&r.func), give),
            Ty::Text => format!("let r = {}_{}(g{});\nOk(r.reply())", kind, rid(&r.func), give),
            _ => format!("let r = {}_{}(g{});\nOk(AsJson(&r).reply())", kind, rid(&r.func), give),
        };
        out.push_str(&format!("fn h_{}(g: &mut G, q: &ApiIn) -> Result<Out, String> {{\n{}{}\n}}\n", rid(&r.func), lets, end));
        table.push_str(&format!("    Route {{ method: {:?}, path: {:?}, run: h_{}, free: {} }},\n", r.method, r.path, rid(&r.func), a.map_or(0, |a| a.kind(&r.func, &c.vars))));
        // the docs: the comment right above a `when` says what it's for
        let above = r.line.checked_sub(2).and_then(|k| raw.get(k)).map(|l| l.trim()).filter(|l| l.starts_with('#')).map(|l| l.trim_start_matches('#').trim().to_string()).unwrap_or_default();
        let sends = r.method != "GET" && r.method != "DELETE";
        let mut ps = Vec::new();
        for (i, (n, t)) in names.iter().zip(&tys).enumerate() {
            if i < r.in_path || !sends {
                ps.push(format!("{{\"name\":{},\"in\":\"{}\",\"required\":true,\"schema\":{}}}", jstr(&no_marks(n)), if i < r.in_path { "path" } else { "query" }, schema(c, *t, 0).0));
            }
        }
        let mut body = String::new();
        if sends && names.len() > r.in_path {
            let rest: Vec<(&String, (String, String))> = names.iter().zip(&tys).skip(r.in_path).map(|(n, t)| (n, schema(c, *t, 0))).collect();
            let (s, x) = if whole {
                rest[0].1.clone()
            } else {
                (
                    format!("{{\"type\":\"object\",\"properties\":{{{}}},\"required\":[{}]}}", rest.iter().map(|(n, s)| format!("{}:{}", jstr(n), s.0)).collect::<Vec<_>>().join(","), rest.iter().map(|(n, _)| jstr(n)).collect::<Vec<_>>().join(",")),
                    format!("{{{}}}", rest.iter().map(|(n, s)| format!("{}:{}", jstr(n), s.1)).collect::<Vec<_>>().join(",")),
                )
            };
            body = format!(",\"requestBody\":{{\"required\":true,\"content\":{{\"application/json\":{{\"schema\":{},\"example\":{}}}}}}}", s, x);
        }
        let ans = match ret {
            Ty::Text => "\"text/plain\":{\"schema\":{\"type\":\"string\"}}".to_string(),
            t => format!("\"application/json\":{{\"schema\":{}}}", if t == Ty::Unit { "{\"type\":\"object\"}".to_string() } else { schema(c, t, 0).0 }),
        };
        let one = format!("\"{}\":{{\"summary\":{},\"parameters\":[{}]{},\"responses\":{{\"200\":{{\"description\":\"it worked\",\"content\":{{{}}}}}}}}}", r.method.to_lowercase(), jstr(&above), ps.join(","), body, ans);
        match paths.iter_mut().find(|p| p.0 == r.path) {
            Some(p) => p.1.push(one),
            None => paths.push((r.path.clone(), vec![one])),
        }
    }
    let spec = format!("{{\"openapi\":\"3.1.0\",\"info\":{{\"title\":\"Lakerek API\",\"version\":\"1\"}},\"paths\":{{{}}}}}", paths.iter().map(|(p, v)| format!("{}:{{{}}}", jstr(p), v.join(","))).collect::<Vec<_>>().join(","));
    out.push_str(&format!("static API: &[Route] = &[\n{}];\nstatic API_SPEC: &str = {:?};\nstatic API_DOCS: &str = {:?};\n", table, spec, API_DOCS));
    (out, jtable, spec)
}
// only there after  import "proof"
const PROOF_WORDS: &[&str] = &["needs", "promise", "always", "prove", "shrinks", "every", "some"];
const PROOF_BUILTINS: &[(&str, i32, &str)] = &[("whole", 1, "whole(n)"), ("before", 1, "before(hero.health)")];
thread_local! {
    static PROOF_ON: std::cell::Cell<bool> = std::cell::Cell::new(false);
    static PAGE_ON: std::cell::Cell<bool> = std::cell::Cell::new(false); // the program has a `page`
    static BROWSER_ON: std::cell::Cell<bool> = std::cell::Cell::new(false); // it uses words only a browser has
    static SHADOW: std::cell::RefCell<HashSet<String>> = std::cell::RefCell::new(HashSet::new());
    static PROOF_IN: std::cell::RefCell<Option<prove::Input>> = std::cell::RefCell::new(None);
    static GRADES: std::cell::RefCell<HashMap<String, bool>> = std::cell::RefCell::new(HashMap::new());
    static REPORT: std::cell::RefCell<Option<prove::Report>> = std::cell::RefCell::new(None);
}
thread_local! {
    static LIB: std::cell::RefCell<LibIn> = std::cell::RefCell::new(LibIn::default());
}
// the words from more.lak that this program uses
#[derive(Default)]
struct LibIn {
    from: usize,                           // their lines come after this one
    lines: Vec<(usize, String)>,           // where each one starts
    texty: HashMap<String, Vec<bool>>,     // which inputs are turned into text first
}
struct LibWord {
    name: String,
    like: String, // empty for the helpers
    code: Vec<&'static str>,
    group: &'static str, // what it's about, for  lakerek words
    any: bool,           // works with any kind of list
}
fn lib_words() -> &'static [LibWord] {
    static L: std::sync::OnceLock<Vec<LibWord>> = std::sync::OnceLock::new();
    L.get_or_init(|| {
        let mut out: Vec<LibWord> = Vec::new();
        let (mut like, mut on, mut any, mut group) = (String::new(), false, false, "Everyday words");
        for l in concat!(include_str!("more.lak"), "\n", include_str!("words.lak")).lines() {
            if let Some(x) = l.strip_prefix("#like ") {
                like = x.trim().to_string();
            } else if let Some(x) = l.strip_prefix("#group ") {
                group = x.trim();
            } else if l == "#any" {
                any = true;
            } else if let Some(x) = l.strip_prefix("function ") {
                out.push(LibWord { name: x.split(' ').next().unwrap().to_string(), like: std::mem::take(&mut like), code: vec![l], group, any: std::mem::take(&mut any) });
                on = true;
            } else if on {
                out.last_mut().unwrap().code.push(l);
                on = l != "end function";
            }
        }
        out
    })
}
fn lib_names() -> impl Iterator<Item = &'static str> {
    lib_words().iter().filter(|w| !w.like.is_empty()).map(|w| w.name.as_str())
}
fn lib_like(n: &str) -> Option<String> {
    let on = LIB.with(|l| l.borrow().lines.iter().any(|x| x.1 == plain(n)));
    lib_words().iter().find(|w| on && w.name == plain(n) && !w.like.is_empty()).map(|w| w.like.split(" -> ").next().unwrap().to_string())
}
// every word on a line that isn't a part of something (hero.sign), with the ones inside "{ }"
fn free_words(t: &[Tok], out: &mut Vec<String>) {
    for (i, x) in t.iter().enumerate() {
        match x {
            Tok::Id(n) if i == 0 || !t[i - 1].is(".") => out.push(n.to_lowercase()),
            Tok::Tpl(s) => {
                for (k, _) in s.match_indices('{') {
                    let inner = &s[k + 1..];
                    let inner = &inner[..plain::hole(&s[k..]).map_or(0, |z| z - 1)];
                    if let Ok(t) = lex(inner, 0) {
                        free_words(&t, out);
                    }
                }
            }
            _ => {}
        }
    }
}
// Easy words can be used next to a program's own names, and more than once with different kinds of values.
// So a word the program also uses as a name, or one that works with any kind of list, gets a mark and a number
// after its name: `first` becomes  firstǀ3 . People never see that part, see `plain`
const MARK: char = '\u{1c0}';
fn plain(n: &str) -> &str {
    n.split(MARK).next().unwrap_or(n)
}
fn no_marks(s: &str) -> String {
    let mut out = String::new();
    let mut skip = false;
    for c in s.chars() {
        skip = c == MARK || (skip && (c.is_ascii_digit() || c == 'b'));
        if !skip {
            out.push(c);
        }
    }
    out
}
fn clean_diag(mut d: Diag) -> Diag {
    d.msg = no_marks(&d.msg);
    d.fix = no_marks(&d.fix);
    d.hl = d.hl.map(|s| no_marks(&s));
    d.swap = d.swap.map(|s| no_marks(&s));
    d.instead = d.instead.map(|s| no_marks(&s));
    d
}
fn lib_at(n: &str) -> Option<usize> {
    static L: std::sync::OnceLock<HashMap<&'static str, usize>> = std::sync::OnceLock::new();
    L.get_or_init(|| lib_words().iter().enumerate().map(|(i, w)| (w.name.as_str(), i)).collect()).get(n).copied()
}
fn soft_word(n: &str) -> bool {
    SOFT.iter().chain(work::list()).any(|b| b.0 == n)
}
// changes the words on a line that aren't a part of something (hero.sign), with the ones inside "{ }" too.
// `f` gets each word and whether a ( comes right after it
fn swap_words(t: &mut [Tok], f: &mut dyn FnMut(&str, bool) -> Option<String>) {
    for i in 0..t.len() {
        let after = i > 0 && t[i - 1].is(".");
        let open = t.get(i + 1).map_or(false, |x| x.is("("));
        match &mut t[i] {
            Tok::Id(n) if !after => {
                if let Some(x) = f(&n.to_lowercase(), open) {
                    *n = x;
                }
            }
            Tok::Tpl(s) => {
                let c: Vec<char> = s.chars().collect();
                let (mut out, mut k, mut depth, mut quote) = (String::new(), 0, 0, None);
                while k < c.len() {
                    if depth > 0 && quote.is_none() && (c[k].is_alphabetic() || c[k] == '_') {
                        let from = k;
                        while k < c.len() && (c[k].is_alphanumeric() || c[k] == '_') {
                            k += 1;
                        }
                        let w: String = c[from..k].iter().collect();
                        let part_of = from > 0 && c[from - 1] == '.';
                        out.push_str(&if part_of { None } else { f(&w.to_lowercase(), c.get(k) == Some(&'(')) }.unwrap_or(w));
                        continue;
                    }
                    match (c[k], quote) {
                        (q, Some(o)) if q == o => quote = None,
                        ('"' | '\'', None) if depth > 0 => quote = Some(c[k]),
                        ('{', None) => depth += 1,
                        ('}', None) if depth > 0 => depth -= 1,
                        _ => {}
                    }
                    out.push(c[k]);
                    k += 1;
                }
                *s = out;
            }
            _ => {}
        }
    }
}
struct Picks {
    fns: HashSet<String>,  // functions and things the program made
    vars: HashSet<String>, // its other names
    made: HashMap<usize, String>,
    todo: Vec<(usize, String)>,
    n: usize,
}
impl Picks {
    fn has(&self, n: &str) -> bool {
        self.fns.contains(n) || self.vars.contains(n)
    }
    fn name(&mut self, k: usize) -> String {
        let w = &lib_words()[k];
        if let Some(n) = self.made.get(&k) {
            return n.clone();
        }
        self.n += 1;
        let n = if w.any || self.has(&w.name) { format!("{}{}{}", w.name, MARK, self.n) } else { w.name.clone() };
        if !w.any {
            self.made.insert(k, n.clone());
        }
        self.todo.push((k, n.clone()));
        n
    }
}
// puts the words this program uses, and hasn't made itself, after its last line
fn add_lib(lines: &mut Vec<(usize, Vec<Tok>)>, raw: &[String]) -> R<()> {
    let mut p = Picks { fns: HashSet::new(), vars: HashSet::new(), made: HashMap::new(), todo: Vec::new(), n: 0 };
    for (_, t) in lines.iter() {
        let first = t.first().and_then(|x| x.id()).unwrap_or("");
        let low = |x: &Tok| x.id().map(|n| n.to_lowercase());
        match first {
            "function" => {
                let skip = if t.get(2).map_or(false, |x| x.is(".")) { 4 } else { 2 };
                if skip == 2 {
                    p.fns.extend(t.get(1).and_then(low));
                }
                p.vars.extend(t.iter().skip(skip).take_while(|x| !x.is("=")).filter_map(low));
            }
            "import" => p.fns.extend(t.last().and_then(low)),
            "thing" => p.fns.extend(t.get(1).and_then(low)),
            "fixed" => p.vars.extend(t.get(1).and_then(low)),
            "live" | "saved" if t.get(2).map_or(false, |x| x.is("=")) => p.vars.extend(t.get(1).and_then(low)),
            "loop" if matches!(t.get(2).and_then(|x| x.id()), Some("in" | "from")) => p.vars.extend(t.get(1).and_then(low)),
            "input" | "checkbox" | "slider" | "choose" | "tabs" | "robot_check" | "field" | "textbox" | "date" | "photo" | "popup" | "rate" if page_on() => p.vars.extend(t.get(1).and_then(low)),
            _ if t.get(1).map_or(false, |x| x.is("=")) => p.vars.extend(t.first().and_then(low)),
            _ => {}
        }
    }
    p.fns.extend(native::FNS.with(|m| m.borrow().keys().cloned().collect::<Vec<_>>()));
    p.fns.extend(sugar::CHOICES.with(|c| c.borrow().keys().cloned().collect::<Vec<_>>()));
    // names.sorted()  is the same as  sorted(names)
    let mut parts: HashSet<String> = HashSet::new();
    let python = lines.iter().any(|(_, t)| matches!(t.first().and_then(|x| x.id()), Some("import" | "from")));
    for (_, t) in lines.iter() {
        match t.first().and_then(|x| x.id()) {
            Some("thing") => parts.extend(t[1..].iter().filter_map(|x| x.id()).map(|x| x.to_lowercase())),
            Some("function") if t.get(2).map_or(false, |x| x.is(".")) => parts.extend(t.get(3).and_then(|x| x.id()).map(|x| x.to_lowercase())),
            _ => {}
        }
    }
    let from = lines.len();
    for (ln, t) in lines.iter_mut() {
        if matches!(t.first().and_then(|x| x.id()), Some("thing" | "import")) {
            continue;
        }
        // the page word qr_code draws what the easy word qr_squares works out
        if page_on() && t.len() > 1 && t[0].id() == Some("qr_code") && !p.has("qr_code") && !t[1].is("=") && !t[1].is("(") {
            let n = p.name(lib_at("qr_squares").unwrap());
            t.insert(1, Tok::Id(n));
        }
        for i in 1..t.len() {
            let after = t[i - 1].is(".") && !(i > 1 && t[i - 2].id().map_or(false, |n| sugar::choice_list(n).is_some()));
            let mut pick = |n: &str| -> Option<String> {
                let n = n.to_lowercase();
                if python || parts.contains(&n) || n.starts_with("lw_") || p.fns.contains(&n) || builtin(&n).is_some() { None } else { lib_at(&n).map(|k| p.name(k)) }
            };
            match &mut t[i] {
                Tok::Id(n) if after => {
                    if let Some(x) = pick(n) {
                        *n = x;
                    }
                }
                Tok::Tpl(s) => {
                    let bits: Vec<String> = s.split('.').skip(1).map(|x| x.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect()).collect();
                    for n in bits {
                        if let Some(x) = pick(&n) {
                            *s = s.replace(&format!(".{}", n), &format!(".{}", x));
                        }
                    }
                }
                _ => {}
            }
        }
        // total = 5   and then   total(prices)   is the easy word, because the ( is right after it
        let joined = |n: &str, src: &str| {
            let c = src.to_lowercase();
            c.match_indices(n).any(|(i, _)| ["(", "{", " {", " of "].iter().any(|s| c[i + n.len()..].starts_with(s)) && !c[..i].ends_with(|x: char| x.is_alphanumeric() || x == '_' || x == '.'))
        };
        let line = raw.get(*ln - 1).map_or("", |s| s.as_str());
        let head = t.first().and_then(|x| x.id()) == Some("function");
        swap_words(t, &mut |n, open| {
            if p.fns.contains(n) || n.starts_with("lw_") {
                return None;
            }
            if p.vars.contains(n) && (head || !open || !joined(n, line)) {
                return None;
            }
            // a page asks with its own box. Other programs ask with yes or no
            if n == "confirm" && open && !page_on() && !browser_on() && !p.has(n) {
                return lib_at("yesno").map(|k| p.name(k));
            }
            if soft_word(n) {
                return if p.vars.contains(n) { Some(format!("{}{}b", n, MARK)) } else { None };
            }
            if builtin(n).is_some() || KEYWORDS.contains(&n) {
                return None;
            }
            lib_at(n).map(|k| p.name(k))
        });
    }
    let mut lib = LibIn { from, ..Default::default() };
    let mut at = 0;
    while at < p.todo.len() {
        let (k, name) = p.todo[at].clone();
        at += 1;
        let w = &lib_words()[k];
        lib.lines.push((lines.len() + 1, w.name.clone()));
        let inputs = w.code[0].split(' ').skip(2).take_while(|x| *x != "=").map(|x| x.starts_with("lt_")).collect();
        lib.texty.insert(name.clone(), inputs);
        for l in &w.code {
            let ln = lines.len() + 1;
            let mut t = lex(l, ln)?;
            swap_words(&mut t, &mut |n, _| {
                if n == w.name {
                    return Some(name.clone());
                }
                if soft_word(n) {
                    return if p.has(n) { Some(format!("{}{}b", n, MARK)) } else { None };
                }
                if builtin(n).is_some() || KEYWORDS.contains(&n) {
                    return None;
                }
                lib_at(n).map(|k| p.name(k))
            });
            lines.push((ln, t));
        }
    }
    LIB.with(|l| *l.borrow_mut() = lib);
    Ok(())
}
// a mistake found inside one of those words is really about the line that used it
fn lib_mistake(d: Diag, src: &str) -> Diag {
    let Some(name) = LIB.with(|l| {
        let l = l.borrow();
        if d.line <= l.from { None } else { l.lines.iter().rev().find(|x| x.0 <= d.line).map(|x| x.1.clone()) }
    }) else { return d };
    let mut hit: Option<(usize, String)> = None;
    for (i, l) in src.lines().enumerate() {
        let mut w = Vec::new();
        free_words(&lex(l, i + 1).unwrap_or_default(), &mut w);
        if let Some(n) = w.into_iter().find(|n| *n == name || (name.starts_with("lw_") && lib_like(n).is_some())) {
            hit = Some((i + 1, n));
            break;
        }
    }
    let Some((line, n)) = hit else { return d };
    if std::env::var("LAKEREK_WORDS_DEBUG").is_ok() {
        eprintln!("{} ({}): {} | {} | {:?}", name, d.line, d.msg, d.fix, d.hl);
    }
    // not allowed here:  allow internet
    if d.msg.starts_with("This program says") {
        let inner = d.hl.clone().unwrap_or_default();
        return Diag { line, msg: d.msg.replace(&format!("`{}`", inner), &format!("`{}`", n)), hl: Some(n), ..d };
    }
    dg(line, format!("`{}` can't work with what it's given here.", n), format!("use it like: {}", lib_like(&n).unwrap_or(n.clone()))).hl(&n)
}
fn proof_on() -> bool {
    PROOF_ON.with(|p| p.get())
}
fn page_on() -> bool {
    PAGE_ON.with(|p| p.get())
}
fn game_list() -> &'static [(&'static str, i32, &'static str)] {
    static L: std::sync::OnceLock<Vec<(&'static str, i32, &'static str)>> = std::sync::OnceLock::new();
    L.get_or_init(|| GAME.iter().map(|g| (g.0, if g.1.chars().any(|c| c.is_uppercase()) { -1 } else { g.1.len() as i32 }, g.3)).collect())
}
fn browser_on() -> bool {
    BROWSER_ON.with(|p| p.get())
}
fn all_builtins() -> impl Iterator<Item = &'static (&'static str, i32, &'static str)> {
    let on = proof_on();
    BUILTINS.iter().chain(SOFT.iter().chain(game_list()).chain(work::list()).filter(|b| !SHADOW.with(|s| s.borrow().contains(b.0)))).chain(PROOF_BUILTINS.iter().filter(move |_| on))
}
// the same, for one word: programs ask this thousands of times
fn one_builtin(n: &str) -> Option<&'static (&'static str, i32, &'static str)> {
    type Words = HashMap<&'static str, &'static (&'static str, i32, &'static str)>;
    static L: std::sync::OnceLock<[Words; 3]> = std::sync::OnceLock::new();
    let [base, soft, proof] = L.get_or_init(|| {
        let map = |it: &mut dyn Iterator<Item = &'static (&'static str, i32, &'static str)>| {
            let mut m = Words::new();
            it.for_each(|b| { m.entry(b.0).or_insert(b); });
            m
        };
        [map(&mut BUILTINS.iter()), map(&mut SOFT.iter().chain(game_list()).chain(work::list())), map(&mut PROOF_BUILTINS.iter())]
    });
    base.get(n).copied()
        .or_else(|| soft.get(n).copied().filter(|_| !SHADOW.with(|s| s.borrow().contains(n))))
        .or_else(|| proof.get(n).copied().filter(|_| proof_on()))
}
const KEYWORDS: &[&str] = &[
    "if", "else", "end", "loop", "loopend", "function", "return", "and", "or", "not",
    "true", "false", "yes", "no", "import", "as", "has",
    "check", "is", "otherwise", "fixed", "thing", "try", "pause", "start", "expect",
];

// {price:2}   {n:,}   {n:,2}   {share:%}   {name:>10}   {n:05}   {n:x}
fn text_look(f: &str) -> bool {
    let num = |s: &str, most: usize| !s.is_empty() && s.len() <= most && s.chars().all(|c| c.is_ascii_digit());
    match f.chars().next() {
        // {price:.2f}  is how other languages write  {price:2}
        Some('.') => num(f[1..].trim_end_matches('f'), 2),
        Some(',') if f.starts_with(",.") => num(f[2..].trim_end_matches('f'), 2),
        Some(',') | Some('%') => f.len() == 1 || num(&f[1..], 2),
        Some('<') | Some('>') | Some('^') => num(&f[1..], 3) || split_look(f).map_or(false, |(_, more)| text_look(more)),
        Some('x') | Some('b') | Some('o') => f.len() == 1,
        // {n:8.2f}
        Some('1'..='9') if f.ends_with('f') => text_look(&format!(">{}", f)),
        _ => num(f, 2) || (f.starts_with('0') && num(f, 3)),
    }
}
// >10,2   is   >10   and   ,2
fn split_look(f: &str) -> Option<(&str, &str)> {
    if !f.starts_with(['<', '>', '^']) {
        return None;
    }
    let k = f[1..].find(|c: char| !c.is_ascii_digit())? + 1;
    (k > 1 && k < 4).then(|| (&f[..k], &f[k..]))
}
fn builtin(n: &str) -> Option<i32> {
    if n.ends_with(MARK) || n.contains(MARK) {
        // an easy word needs the built-in one, even if the program has a name like it
        return n.strip_suffix('b').and_then(|n| n.strip_suffix(MARK)).and_then(|n| SOFT.iter().find(|b| b.0 == n)).map(|b| b.1);
    }
    one_builtin(n).map(|b| b.1)
}
fn example(n: &str) -> String {
    one_builtin(n).map_or(String::new(), |b| b.2.to_string())
}
fn reserved(n: &str) -> bool {
    KEYWORDS.contains(&n) || builtin(n).is_some() || (proof_on() && PROOF_WORDS.contains(&n))
}

// ----------------------------------------------------------------- expression parser

struct EP<'a> {
    t: &'a [Tok],
    p: usize,
    ln: usize,
    funcs: &'a HashMap<String, usize>,
    imports: &'a HashSet<String>, // imported names win over built-in words
    line: bool,                   // a line of its own that starts with a call: the call gets all of the line
    juxt: usize,                  // >0 while reading inputs written without brackets
    split: bool,                  // ... where  2 -1  is two numbers
    percent: usize,               // where the last  18%  ended
    known: &'a HashSet<String>,   // every variable name in the program
}

fn b(e: Expr) -> Box<Expr> {
    Box::new(e)
}

impl<'a> EP<'a> {
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.p)
    }
    // does the ( here have a comma in it?
    // the commas from here to the end that aren't inside brackets
    fn commas_left(&self) -> usize {
        let mut d = 0;
        self.t[self.p.min(self.t.len())..].iter().filter(|x| {
            d += (x.is("(") || x.is("[") || x.is("[i")) as i32 - (x.is(")") || x.is("]")) as i32;
            d == 0 && x.is(",")
        }).count()
    }
    fn comma_inside(&self) -> bool {
        let mut d = 0;
        for x in &self.t[self.p..] {
            d += (x.is("(") || x.is("[") || x.is("[i")) as i32 - (x.is(")") || x.is("]")) as i32;
            if d == 0 || d == 1 && x.is(",") {
                return d == 1;
            }
        }
        false
    }
    fn sym(&mut self, s: &str) -> bool {
        if self.peek().map_or(false, |t| t.is(s)) {
            self.p += 1;
            true
        } else {
            false
        }
    }
    fn kw(&mut self, k: &str) -> bool {
        if self.peek().and_then(|t| t.id()) == Some(k) {
            self.p += 1;
            true
        } else {
            false
        }
    }
    fn at_stop(&self) -> bool {
        match self.peek() {
            None => true,
            Some(t) => t.is(")") || t.is("]") || t.is(",") || (t.id() == Some("then") && !self.known.contains("then")) || (t.id() == Some("between") && self.has_between()),
        }
    }

    fn expr(&mut self) -> R<Expr> {
        let mut l = self.and()?;
        while self.kw("or") {
            let r = self.and()?;
            l = Expr::Bin("or", b(l), b(r));
        }
        Ok(l)
    }
    fn and(&mut self) -> R<Expr> {
        let mut l = self.not()?;
        while self.kw("and") {
            let r = self.not()?;
            l = Expr::Bin("and", b(l), b(r));
        }
        Ok(l)
    }
    fn not(&mut self) -> R<Expr> {
        if self.kw("not") {
            Ok(Expr::Not(b(self.not()?)))
        } else {
            self.cmp()
        }
    }
    fn cmp_op(&mut self) -> Option<&'static str> {
        if self.kw("has") || self.peek().and_then(|t| t.id()) == Some("contains") && !self.funcs.contains_key("contains") && self.t.get(self.p + 1).map_or(false, |t| matches!(t, Tok::Str(_) | Tok::Tpl(_) | Tok::Num(_) | Tok::Sym("[" | "(")) || t.id().is_some()) && self.soft_kw("contains") {
            return Some("has");
        }
        // if name is "Sam"     if name is not "Sam"     if age is over 12
        if self.kw("is") {
            return Some(if self.kw("not") { "!=" } else if self.soft_kw("over") { ">" } else if self.soft_kw("under") { "<" } else { "==" });
        }
        for (s, op) in [("<=", "<="), (">=", ">="), ("==", "=="), ("!=", "!="), ("<", "<"), (">", ">"), ("=", "==")] {
            if self.sym(s) {
                return Some(op);
            }
        }
        None
    }
    fn has_between(&self) -> bool {
        self.funcs.get("between") == Some(&3)
    }
    fn soft_kw(&mut self, w: &str) -> bool {
        !self.known.contains(w) && self.kw(w)
    }
    fn cmp(&mut self) -> R<Expr> {
        let l = self.add()?;
        // if age is between 13 and 19     if "Sam" is in names     if "Sam" is not in names
        if self.peek().and_then(|t| t.id()) == Some("is") {
            let next = |k: usize| self.t.get(self.p + k).and_then(|t| t.id());
            if next(1) == Some("in") || next(1) == Some("not") && next(2) == Some("in") || next(1) == Some("between") && self.has_between() {
                self.p += 1;
            }
        }
        // if name starts with "S"     if file ends with ".png"
        if self.juxt == 0 {
            for (said, w) in [("starts", "starts"), ("begins", "starts"), ("startswith", "starts"), ("ends", "ends"), ("endswith", "ends")] {
                let next = self.t.get(self.p + 1);
                if !self.funcs.contains_key(w) && !self.known.contains(said) && self.peek().and_then(|t| t.id()) == Some(said) && next.map_or(false, |t| matches!(t, Tok::Str(_) | Tok::Tpl(_)) || t.id().is_some()) {
                    self.p += 1;
                    self.soft_kw("with");
                    return Ok(Expr::Call(w.into(), vec![l, self.add()?]));
                }
            }
            // if bag does not contain "key"
            let next = |k: usize| self.t.get(self.p + k).and_then(|t| t.id());
            if next(0) == Some("does") && !self.known.contains("does") {
                let not = next(1) == Some("not");
                if matches!(next(1 + not as usize), Some("contain" | "have" | "include" | "has")) {
                    self.p += 2 + not as usize;
                    let e = Expr::Bin("has", b(self.add()?), b(Expr::Num(0.0)));
                    let Expr::Bin(_, r, _) = e else { unreachable!() };
                    let e = Expr::Bin("has", b(l), r);
                    return Ok(if not { Expr::Not(b(e)) } else { e });
                }
            }
            // nums where item > 3
            if self.peek().and_then(|t| t.id()) == Some("where") && self.p + 1 < self.t.len() && self.soft_kw("where") {
                return Ok(Expr::Each(true, b(l), b(self.expr()?)));
            }
            // if name is empty     if n is even     if answer is not a number
            if self.peek().and_then(|t| t.id()) == Some("is") {
                let word = |k: usize| self.t.get(self.p + k).and_then(|t| t.id()).filter(|w| !self.known.contains(*w) && !self.funcs.contains_key(*w));
                let not = word(1) == Some("not");
                let k = 1 + not as usize;
                let any = |k: usize| self.t.get(self.p + k).and_then(|t| t.id()).map(plain);
                let (e, used) = match if any(k) == Some("a") && any(k + 1) == Some("number") { (Some("a"), Some("number")) } else { (word(k), word(k + 1)) } {
                    (Some("empty"), _) => (Expr::Bin("==", b(Expr::Call("length".into(), vec![l.clone()])), b(Expr::Num(0.0))), 1),
                    (Some(w @ ("even" | "odd")), _) => (Expr::Bin("==", b(Expr::Bin("%", b(l.clone()), b(Expr::Num(2.0)))), b(Expr::Num((w == "odd") as u8 as f64))), 1),
                    (Some("a"), Some("number")) if !self.funcs.contains_key("isnumber") => (Expr::Call("isnumber".into(), vec![l.clone()]), 2),
                    _ => (Expr::Num(0.0), 0),
                };
                // is empty  is the last thing in its check
                let done = self.t.get(self.p + k + used).map_or(true, |t| t.is(")") || t.is(",") || t.is("]") || t.id().map_or(false, |w| matches!(w, "and" | "or" | "then" | "else")));
                if used > 0 && done {
                    self.p += k + used;
                    return Ok(if not { Expr::Not(b(e)) } else { e });
                }
            }
        }
        if self.has_between() && self.soft_kw("between") {
            let low = self.add()?;
            if !self.kw("and") {
                return Err(dg(self.ln, "`between` needs two numbers with `and` in the middle.", "like: if age between 13 and 19").hl("between"));
            }
            return Ok(Expr::Call("between".into(), vec![l, low, self.add()?]));
        }
        // if "Sam" in names        if 3 not in numbers
        let not_in = !self.known.contains("in") && self.peek().and_then(|t| t.id()) == Some("not") && self.t.get(self.p + 1).and_then(|t| t.id()) == Some("in");
        if not_in {
            self.p += 1;
        }
        if self.soft_kw("in") {
            let e = Expr::Bin("has", b(self.add()?), b(l));
            return Ok(if not_in { Expr::Not(b(e)) } else { e });
        }
        if let Some(op) = self.cmp_op() {
            let r = self.add()?;
            let at = self.p;
            if let Some(op2) = self.cmp_op() {
                // 0 < x < 10
                let way = |o: &str| if o.starts_with('<') { 1 } else if o.starts_with('>') { 2 } else { 0 };
                if way(op) > 0 && way(op) == way(op2) && matches!(r, Expr::Var(_) | Expr::Num(_) | Expr::Dot(_, _, None) | Expr::Index(..)) {
                    let z = self.add()?;
                    return Ok(Expr::Bin("and", b(Expr::Bin(op, b(l), b(r.clone()))), b(Expr::Bin(op2, b(r), b(z)))));
                }
                self.p = at;
                return Err(dg(self.ln, "Only compare two things at a time.", "join checks with `and`, like: age > 12 and age < 20"));
            }
            return Ok(Expr::Bin(op, b(l), b(r)));
        }
        Ok(l)
    }
    fn add(&mut self) -> R<Expr> {
        let mut l = self.mul()?;
        loop {
            if self.sym("+") {
                let from = self.p;
                let r = self.mul()?;
                if self.percent == self.p && self.p == from + 2 {
                    l = Expr::Bin("*", b(l), b(Expr::Bin("+", b(Expr::Num(1.0)), b(r))));
                    continue;
                }
                l = Expr::Bin("+", b(l), b(r));
            } else if self.split && self.juxt > 0 && matches!(self.peek(), Some(Tok::Sym("-n"))) {
                return Ok(l);
            } else if self.sym("-") {
                let from = self.p;
                let r = self.mul()?;
                if self.percent == self.p && self.p == from + 2 {
                    l = Expr::Bin("*", b(l), b(Expr::Bin("-", b(Expr::Num(1.0)), b(r))));
                    continue;
                }
                l = Expr::Bin("-", b(l), b(r));
            } else {
                return Ok(l);
            }
        }
    }
    fn mul(&mut self) -> R<Expr> {
        let mut l = self.unary()?;
        loop {
            if self.sym("//") {
                let r = self.unary()?;
                l = Expr::Call("floor".into(), vec![Expr::Bin("/", b(l), b(r))]);
                continue;
            }
            // 18%   is 18 out of 100.   total + 18%   is total and 18% more
            if self.peek().map_or(false, |t| t.is("%")) && self.t.get(self.p + 1).map_or(true, |t| matches!(t, Tok::Sym(")" | "," | "]" | "+" | "-" | "*" | "/" | "=" | "==" | "<" | ">" | "<=" | ">=" | "!=")) || t.id().map_or(false, |w| matches!(w, "and" | "or" | "then" | "else"))) {
                self.p += 1;
                self.percent = self.p;
                l = Expr::Bin("/", b(l), b(Expr::Num(100.0)));
                continue;
            }
            let op = if self.sym("*") { "*" } else if self.sym("/") { "/" } else if self.sym("%") { "%" } else { return Ok(l) };
            l = Expr::Bin(op, b(l), b(self.unary()?));
        }
    }
    fn unary(&mut self) -> R<Expr> {
        if self.sym("-") {
            return Ok(Expr::Neg(b(self.unary()?)));
        }
        let mut e = self.primary()?;
        loop {
            // split(line, ",")[2]
            if self.sym("[i") {
                e = self.place(e)?;
                continue;
            }
            if !self.sym(".") {
                break;
            }
            let name = match self.peek() {
                Some(Tok::Id(n)) => n.clone(),
                _ => return Err(dg(self.ln, "Write a name after the dot.", "like: math.sqrt(16)").hl(".")),
            };
            self.p += 1;
            let low = name.to_lowercase();
            let arity = self.funcs.iter().find(|(k, _)| k.contains('.') && k.ends_with(&format!(".{}", low))).map(|(_, a)| *a - 1);
            let args = if self.sym("(") {
                Some(self.args(&name)?)
            } else if let Some(n) = arity {
                // a thing's function: hero.hit 10
                let mut a = Vec::new();
                if n >= 2 {
                    self.juxt += 1;
                }
                for i in 0..n {
                    if self.at_stop() && !self.peek().map_or(false, |t| t.is(",")) {
                        break;
                    }
                    if i > 0 {
                        self.sym(",");
                    }
                    let x = self.unary();
                    if x.is_err() && n >= 2 {
                        self.juxt -= 1;
                    }
                    a.push(x?);
                }
                if n >= 2 {
                    self.juxt -= 1;
                }
                Some(a)
            } else {
                None
            };
            let args = match args {
                Some(a) => Some(self.fill_in(&name, a, true)?),
                None => None,
            };
            e = Expr::Dot(b(e), name, args);
        }
        // 2 ** 10 is 2 to the power of 10
        if self.sym("**") {
            let r = self.unary()?;
            let p = if soft_word("power") && builtin("power").is_none() { format!("power{}b", MARK) } else { "power".into() };
            return Ok(Expr::Call(p, vec![e, r]));
        }
        Ok(e)
    }
    // the rest of  names[2]   names[-1]   names[1 to 3] (the last one is in it too)   names[2 to end], after the [
    fn place(&mut self, of: Expr) -> R<Expr> {
        let saved = std::mem::replace(&mut self.juxt, 0);
        let r = self.place_in(of);
        self.juxt = saved;
        r
    }
    fn place_in(&mut self, of: Expr) -> R<Expr> {
        let len = |e: &Expr| Expr::Call("length".into(), vec![e.clone()]);
        // counting from the back: -1 is the last one
        let back = |e: &Expr, i: Expr| match i {
            Expr::Neg(n) if matches!(*n, Expr::Num(_)) => Expr::Bin("-", b(len(e)), n),
            i => i,
        };
        let i = self.expr()?;
        let i = back(&of, i);
        if self.soft_kw("to") {
            // the last place is in it too, and `part` stops just before the one it's given
            let z = if self.kw("end") { len(&of) } else { let z = self.expr()?; match back(&of, z) { Expr::Num(n) => Expr::Num(n + 1.0), z => Expr::Bin("+", b(z), b(Expr::Num(1.0))) } };
            if !self.sym("]") {
                return Err(dg(self.ln, "A `[` is never closed.", "add a `]`, like: names[1 to 3]").hl("["));
            }
            return Ok(Expr::Call("part".into(), vec![of, i, z]));
        }
        if !self.sym("]") {
            return Err(dg(self.ln, "A `[` is missing its closing `]`.", format!("like: {}[2]", if let Expr::Var(n) = &of { n.as_str() } else { "names" })).hl("["));
        }
        Ok(Expr::Index(b(of), b(i)))
    }
    // puts named inputs in their place, and ready-made values where nothing was given
    fn fill_in(&self, n: &str, args: Vec<Expr>, dot: bool) -> R<Vec<Expr>> {
        let named = args.iter().any(|a| matches!(a, Expr::Call(x, _) if x == "named__"));
        let Some(sig) = sugar::sig_of(n, dot) else { return Ok(args) };
        if !named && args.len() >= sig.len() {
            return Ok(args);
        }
        let mut got: Vec<Option<Expr>> = vec![None; sig.len()];
        let mut names = false;
        let given = args.clone();
        for (k, a) in args.into_iter().enumerate() {
            match a {
                Expr::Call(x, mut v) if x == "named__" => {
                    names = true;
                    let val = v.pop().unwrap();
                    let Some(Expr::Str(p)) = v.pop() else { continue };
                    let at = sig.iter().position(|s| s.0 == p).unwrap();
                    if got[at].is_some() {
                        return Err(dg(self.ln, format!("`{}` is given twice.", p), "take one of them out.").hl(&p));
                    }
                    got[at] = Some(val);
                }
                _ if names => return Err(dg(self.ln, "Inputs with a name go after the others.", format!("like: {}(\"Sam\", {} = 2)", n, sig.last().map_or("times", |s| s.0.as_str()))).hl(n)),
                a if k < got.len() => got[k] = Some(a),
                _ => return Ok(given),
            }
        }
        let mut out = Vec::new();
        for (g, (p, or)) in got.into_iter().zip(&sig) {
            match (g, or) {
                (Some(e), _) => out.push(e),
                (None, Some(t)) => {
                    let mut ep = EP { t, p: 0, ln: self.ln, funcs: self.funcs, imports: self.imports, juxt: 0, split: false, percent: 0, known: self.known, line: false };
                    out.push(ep.expr()?);
                }
                (None, None) if named || sig.iter().any(|s| s.1.is_some()) => return Err(dg(self.ln, format!("`{}` still needs its `{}`.", n, p), format!("write a value for {} too.", p)).hl(n)),
                _ => return Ok(given),
            }
        }
        Ok(out)
    }
    // inputs inside ( ), after the ( was read
    fn args(&mut self, n: &str) -> R<Vec<Expr>> {
        let saved = std::mem::replace(&mut self.juxt, 0);
        let r = self.args_in(n);
        self.juxt = saved;
        r
    }
    fn args_in(&mut self, n: &str) -> R<Vec<Expr>> {
        let mut args = Vec::new();
        if self.sym(")") {
            return Ok(args);
        }
        let words = n == "dictionary" && !self.funcs.contains_key(n);
        loop {
            // dictionary(pizza = 200, "ice cream" = 90)  is the same as  dictionary("pizza", 200, "ice cream", 90)
            if words && args.len() % 2 == 0 && self.t.get(self.p + 1).map_or(false, |q| q.is("=")) {
                if let Some(Tok::Id(k) | Tok::Str(k)) = self.peek().cloned() {
                    args.push(Expr::Str(k));
                    self.p += 2;
                }
            }
            // dictionary("pizza" = 200, "burger = 150")   the quote mark is in the wrong place
            if let (true, Some(Tok::Str(k))) = (words && args.len() % 2 == 0 && self.t.get(self.p + 1).map_or(true, |q| q.is(",") || q.is(")")), self.peek()) {
                let bad = k.split_once('=').map(|(a, v)| (a.trim(), v.trim())).filter(|(a, v)| !a.is_empty() && !v.is_empty() && !v.starts_with('='));
                let pairs = self.t.get(self.p + 1).map_or(true, |q| q.is(")")) || self.t.get(self.p + 3).map_or(false, |q| q.is("="));
                if let Some((a, v)) = bad.filter(|_| pairs) {
                    let right = format!("\"{}\" = {}", a, v);
                    return Err(dg(self.ln, format!("The second quote mark goes after `{}`, before the `=`.", a), format!("write it like this:  {}", right)).hl(&format!("\"{}\"", k)).swap(&right));
                }
            }
            // greet("Sam", times = 3)
            let name = match (self.peek(), self.t.get(self.p + 1)) {
                (Some(Tok::Id(p)), Some(q)) if q.is("=") => {
                    let dot = self.funcs.get(n).is_none();
                    let sig = sugar::sig_of(n, dot);
                    if sig.as_ref().map_or(false, |s| !s.iter().any(|x| x.0 == *p) && !self.known.contains(p) && !matches!(p.as_str(), "count" | "item" | "problem" | "me") && !reserved(p)) {
                        let s = sig.unwrap();
                        let d = dg(self.ln, format!("`{}` has no input called `{}`.", n, p), format!("its inputs are: {}", s.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join(", "))).hl(p);
                        return Err(match suggest(p, s.iter().map(|x| x.0.as_str())) { Some(g) => d.swap(&g), None => d });
                    }
                    sig.filter(|s| s.iter().any(|x| x.0 == *p)).map(|_| p.clone())
                }
                _ => None,
            };
            if name.is_some() {
                self.p += 2;
            }
            let e = self.expr()?;
            args.push(match name { Some(p) => Expr::Call("named__".into(), vec![Expr::Str(p), e]), None => e });
            if self.sym(")") {
                return Ok(args);
            }
            if !self.sym(",") {
                return Err(match self.peek() {
                    None => dg(self.ln, format!("The `(` after `{}` is missing its closing `)`.", n), "add `)` at the end."),
                    Some(t) => dg(self.ln, format!("There's something missing before `{}`.", t.show()), "put commas between the inputs, like: random(1, 10)").hl(&t.show()),
                });
            }
        }
    }
    fn primary(&mut self) -> R<Expr> {
        let t = match self.peek() {
            None => return Err(dg(self.ln, "This line stops too early: something is missing at the end.", "finish it, like: age < 12   or   \"hello\"")),
            Some(t) => t.clone(),
        };
        self.p += 1;
        match t {
            Tok::Num(v) => Ok(Expr::Num(v)),
            Tok::Str(s) => Ok(Expr::Str(s)),
            Tok::Tpl(s) => self.template(&s),
            // [4, 8, 2]  is the same as  list(4, 8, 2)
            Tok::Sym("[") => {
                let saved = std::mem::replace(&mut self.juxt, 0);
                let mut args = Vec::new();
                while !self.peek().map_or(true, |t| t.is("]")) {
                    args.push(self.expr()?);
                    if !self.sym(",") {
                        break;
                    }
                }
                self.juxt = saved;
                if !self.sym("]") {
                    if let Some(t) = self.peek().filter(|t| !t.is(")") && self.t[self.p..].iter().any(|t| t.is("]"))) {
                        let s = t.show();
                        return Err(dg(self.ln, format!("There's a comma missing before `{}`.", s), "put commas between the things in a list, like: [4, 8, 2]").hl(&s));
                    }
                    return Err(dg(self.ln, "A `[` is missing its closing `]`.", "a list looks like: [4, 8, 2]").hl("["));
                }
                Ok(Expr::Call("list".into(), args))
            }
            Tok::Sym("(") => {
                let saved = std::mem::replace(&mut self.juxt, 0);
                let e = self.expr()?;
                self.juxt = saved;
                if !self.sym(")") {
                    return Err(dg(self.ln, "A `(` is missing its closing `)`.", "add `)` where the bracket should end.").hl("("));
                }
                Ok(e)
            }
            Tok::Id(n) => match n.as_str() {
                "true" | "yes" => Ok(Expr::Bool(true)),
                "false" | "no" => Ok(Expr::Bool(false)),
                // every nums, item > 0   /   some(nums, item = 3)
                // any(scores, item > 50)     all(scores, item > 50)
                "any" | "all" if !self.funcs.contains_key(&n) && self.peek().map_or(false, |t| t.is("(")) && self.comma_inside() && builtin("some").is_some() => {
                    self.p += 1;
                    let saved = std::mem::replace(&mut self.juxt, 0);
                    let over = self.add()?;
                    if !self.sym(",") {
                        return Err(dg(self.ln, format!("Write `{}`, then a list, a comma, and a check.", n), format!("like: {}(scores, item > 50)", n)).hl(&n));
                    }
                    let check = self.expr()?;
                    self.juxt = saved;
                    if !self.sym(")") {
                        return Err(dg(self.ln, format!("The `(` after `{}` is missing its closing `)`.", n), "add `)` where the check ends.").hl(&n));
                    }
                    Ok(Expr::Quant(n == "all", b(over), b(check)))
                }
                "every" | "some" | "only" | "each" if proof_on() && (n == "every" || n == "some") || builtin(&n).is_some() => {
                    let how = || match n.as_str() {
                        "only" => dg(self.ln, "Write `only`, then a list, a comma, and a check.", "like: only(scores, item > 50)").hl(&n),
                        "each" => dg(self.ln, "Write `each`, then a list (or how many), a comma, and what to make from each thing.", "like: each(scores, item * 2)").hl(&n),
                        _ => dg(self.ln, format!("Write `{}`, then a list (or how many), a comma, and a check.", n), format!("like: {} nums, item > 0", n)).hl(&n),
                    };
                    let how = how();
                    let br = self.sym("(");
                    let saved = std::mem::replace(&mut self.juxt, 0);
                    let over = self.add()?;
                    if !self.sym(",") {
                        return Err(how);
                    }
                    let check = self.expr()?;
                    self.juxt = saved;
                    if br && !self.sym(")") {
                        return Err(dg(self.ln, format!("The `(` after `{}` is missing its closing `)`.", n), "add `)` where the check ends.").hl(&n));
                    }
                    Ok(if n == "only" || n == "each" { Expr::Each(n == "only", b(over), b(check)) } else { Expr::Quant(n == "every", b(over), b(check)) })
                }
                // count(orders, item.paid)  is how many of them are   count(names)  is how many there are
                "count" if self.peek().map_or(false, |t| t.is("(")) && !self.known.contains("count") && !self.funcs.contains_key("count") && (self.juxt == 0 || self.comma_inside()) => {
                    self.p += 1;
                    let saved = std::mem::replace(&mut self.juxt, 0);
                    let mut over = self.add()?;
                    if self.sym(",") {
                        over = Expr::Each(true, b(over), b(self.expr()?));
                    }
                    self.juxt = saved;
                    if !self.sym(")") {
                        return Err(dg(self.ln, "The `(` after `count` is missing its closing `)`.", "like: count(scores, item > 50)").hl("count"));
                    }
                    Ok(Expr::Call("length".into(), vec![over]))
                }
                // p = first_where(players, item.name = who, nobody)
                "first_where" | "place_where" if builtin(&n).is_some() => {
                    let one = n == "first_where";
                    let how = dg(self.ln, format!("Write `{}`, then a list, a comma, and a check.", n), format!("like: {}(players, item.name = \"Sam\")", n)).hl(&n);
                    let br = self.sym("(");
                    let saved = std::mem::replace(&mut self.juxt, 0);
                    let over = self.add()?;
                    if !self.sym(",") {
                        return Err(how);
                    }
                    let mut all = vec![Expr::Each(one, b(over), b(self.expr()?))];
                    if one && br && self.sym(",") {
                        all.push(self.expr()?);
                    }
                    self.juxt = saved;
                    if br && !self.sym(")") {
                        return Err(dg(self.ln, format!("The `(` after `{}` is missing its closing `)`.", n), "add `)` where the check ends.").hl(&n));
                    }
                    Ok(Expr::Call(n, all))
                }
                // size = if big then 10 else 5
                "if" => {
                    let how = |ln| dg(ln, "An `if` inside a line needs `then` and `else`.", "like: size = if big then 10 else 5").hl("if");
                    let saved = std::mem::replace(&mut self.juxt, 0);
                    let c = self.expr()?;
                    self.sym(",");
                    if !self.soft_kw("then") {
                        return Err(how(self.ln));
                    }
                    let a = self.expr()?;
                    self.sym(",");
                    if !self.kw("else") {
                        return Err(how(self.ln));
                    }
                    let z = self.expr()?;
                    self.juxt = saved;
                    Ok(Expr::Call("either__".into(), vec![c, a, z]))
                }
                // choices mood has happy, sad   ->   mood.happy
                _ if self.peek().map_or(false, |t| t.is(".")) && sugar::choice_list(&n).is_some() => {
                    let all = sugar::choice_list(&n).unwrap();
                    self.p += 1;
                    let x = self.peek().and_then(|t| t.id()).unwrap_or("").to_lowercase();
                    self.p += 1;
                    if x == "all" {
                        return Ok(Expr::Call("list".into(), all.into_iter().map(Expr::Str).collect()));
                    }
                    if !all.contains(&x) {
                        let d = dg(self.ln, format!("`{}` isn't one of the choices for `{}`.", x, n), format!("use one of: {}", all.join(", "))).hl(&x);
                        return Err(match suggest(&x, all.iter().map(|s| s.as_str())) { Some(s) => d.swap(&s), None => d });
                    }
                    Ok(Expr::Str(x))
                }
                _ if self.imports.contains(&n) => Ok(Expr::Var(n)),
                // tint = red    (but  red("hello")  or  print red "hello"  is red text)
                c if COLOURS.contains(&c) && !self.known.contains(c) && !self.funcs.contains_key(c) && match self.peek() {
                    None => true,
                    Some(Tok::Id(x)) => KEYWORDS.contains(&x.as_str()) || x == "then",
                    Some(Tok::Sym(s)) => !matches!(*s, "(" | "[" | "[i"),
                    _ => false,
                } => Ok(Expr::Str(n)),
                _ if builtin(&n).is_some() || self.funcs.contains_key(&n) => self.call(n),
                _ if KEYWORDS.contains(&n.as_str()) => Err(dg(self.ln, format!("`{}` can't go here.", n), "check the order of the words on this line.").hl(&n)),
                // the start of a new line inside some text
                "newline" if !self.known.contains("newline") => Ok(Expr::Str("\n".into())),
                _ => {
                    if self.sym("[i") {
                        return self.place(Expr::Var(n));
                    }
                    // names (i + 1)  -> a place worked out in brackets
                    if self.known.contains(&n) && self.peek().map_or(false, |t| t.is("(")) && self.t.get(self.p + 1).map_or(false, |t| t.is(")")) {
                        return Err(dg(self.ln, format!("`{}` is a value, not a function, so it can't have ( ) after it.", n), format!("write just:  {}", n)).hl(&format!("{}()", n)).swap(&n));
                    }
                    if self.juxt == 0 && self.known.contains(&n) && self.peek().map_or(false, |t| t.is("(")) {
                        let i = self.primary()?;
                        return Ok(Expr::Index(b(Expr::Var(n)), b(i)));
                    }
                    if self.peek().map_or(false, |t| t.is("(")) {
                        let names: Vec<&str> = all_builtins().map(|b| b.0).chain(self.funcs.keys().map(|s| s.as_str())).chain(lib_names().map(|s| -> &str { s })).collect();
                        let d = dg(self.ln, format!("I don't know a word called `{}`.", n), "");
                        if let Some(s) = foreign::name_for(&n) {
                            let d = Diag { msg: format!("Lakerek's word for `{}` is `{}`.", n, s), fix: format!("write it like: {}", lib_like(s).or_else(|| lib_words().iter().find(|w| w.name == s).map(|w| w.like.split(" -> ").next().unwrap().to_string())).unwrap_or_else(|| example(s))), ..d }.hl(&n);
                            return Err(if s == "only" || s == "each" { d } else { d.swap(s) });
                        }
                        return Err(match suggest(&n, names.into_iter()) {
                            Some(s) => Diag { fix: format!("did you mean `{}`?", s), ..d }.hl(&n).swap(&s),
                            None => Diag { fix: format!("make it first, like: function {} =", n), ..d }.hl(&n),
                        });
                    }
                    // names 2  /  names count  -> one thing out of a list
                    let idx = match self.peek() {
                        Some(Tok::Num(_)) | Some(Tok::Str(_)) => self.juxt == 0,
                        Some(Tok::Id(x)) => self.juxt == 0 && !KEYWORDS.contains(&x.as_str()) && !matches!(x.as_str(), "to" | "from" | "in") && (!matches!(x.as_str(), "then" | "between" | "starts" | "begins" | "startswith" | "ends" | "endswith" | "contains" | "where" | "does") || self.known.contains(x) || self.funcs.contains_key(x) && !matches!(x.as_str(), "starts" | "ends" | "between" | "then")),
                        _ => false,
                    };
                    if idx {
                        let i = self.unary()?;
                        let mut e = Expr::Index(b(Expr::Var(n)), b(i));
                        // grid 2 3  -> the 3rd thing in the 2nd list
                        while matches!(self.peek(), Some(Tok::Num(_))) {
                            let i = self.unary()?;
                            e = Expr::Index(b(e), b(i));
                        }
                        return Ok(e);
                    }
                    Ok(Expr::Var(n))
                }
            },
            other => {
                let s = other.show();
                if (s == ")" || s == ",") && self.p > 1 {
                    return Err(dg(self.ln, format!("Something is missing before the `{}`.", s), "write a value there, or take out the extra sign.").hl(&s));
                }
                Err(dg(self.ln, format!("I didn't expect `{}` here.", s), "check this part of the line for a typo.").hl(&s))
            }
        }
    }
    // "score: {score}"  ->  "score: " + text(score). A { } that isn't a value stays as it is.
    fn template(&mut self, s: &str) -> R<Expr> {
        let mut parts: Vec<Expr> = Vec::new();
        let mut lit = String::new();
        let mut rest = s;
        while let Some(a) = rest.find('{') {
            let Some(len) = plain::hole(&rest[a..]) else {
                look::braces(self.ln, &rest[a + 1..], self.known);
                break;
            };
            let mut inner = &rest[a + 1..a + len];
            // {price:2}  two decimals    {n:,}  1,234    {name:>10}  lined up    {share:%}  percent
            let look = inner.rsplit_once(':').filter(|(v, f)| {
                // only for a name that's really there: "{x:1}" can also be plain text
                text_look(f) && lex(v, self.ln).map_or(false, |t| (t.len() > 2 && t.iter().any(|x| matches!(x, Tok::Sym("+" | "-" | "-n" | "*" | "/" | "%" | "**" | "//")))) || t.iter().find_map(|x| x.id()).map_or(false, |n| self.known.contains(n) || self.funcs.contains_key(n) || builtin(n).is_some() || sugar::choice_list(n).is_some()))
            }).map(|(v, f)| {
                inner = v;
                match split_look(f) {
                    Some((side, more)) => format!("{}{}", side, more),
                    None if f.starts_with(|c: char| c.is_ascii_digit()) && f.contains('.') => format!(">{}", f),
                    None => f.replace('.', "").trim_end_matches('f').to_string(),
                }
            });
            let parsed = lex(inner, self.ln).ok().filter(|t| !t.is_empty()).and_then(|t| {
                let mut ep = EP { t: &t, p: 0, ln: self.ln, funcs: self.funcs, imports: self.imports, juxt: 0, split: false, percent: 0, known: self.known, line: false };
                match ep.expr() {
                    Ok(e) if ep.p == t.len() => Some(e),
                    _ => None,
                }
            });
            lit.push_str(&rest[..a]);
            match parsed {
                Some(e) => {
                    if !lit.is_empty() {
                        parts.push(Expr::Str(std::mem::take(&mut lit)));
                    }
                    let e = Expr::Call("text".into(), vec![e]);
                    // {price:>10,.2f}  is the number the way  ,.2f  says, then lined up
                    let (e, look) = match look.as_deref().and_then(split_look) { Some((side, more)) => (Expr::Call("text".into(), vec![Expr::Call("lw_show".into(), vec![e, Expr::Str(more.replace('.', "").trim_end_matches('f').into())])]), Some(side.to_string())), None => (e, look) };
                    parts.push(match look { Some(f) => Expr::Call("lw_show".into(), vec![e, Expr::Str(f)]), None => e });
                }
                None => {
                    look::braces(self.ln, inner, self.known);
                    lit.push_str(&no_marks(&rest[a..a + len + 1]))
                }
            }
            rest = &rest[a + len + 1..];
        }
        lit.push_str(rest);
        if !lit.is_empty() || parts.is_empty() {
            parts.push(Expr::Str(lit));
        }
        let mut it = parts.into_iter();
        let first = it.next().unwrap();
        Ok(it.fold(first, |acc, p| Expr::Bin("+", b(acc), b(p))))
    }
    fn call(&mut self, n: String) -> R<Expr> {
        let arity = builtin(&n).unwrap_or_else(|| self.funcs[&n] as i32);
        let mut args = Vec::new();
        // pressed left  /  pressed space  /  pressed a
        // key left  works too, unless `left` is one of your own variables
        const KEYS: [&str; 15] = ["left", "right", "up", "down", "space", "enter", "escape", "shift", "tab", "ctrl", "alt", "backspace", "click", "rightclick", "middleclick"];
        let bare = n == "key" && matches!(self.peek(), Some(Tok::Id(k)) if !self.known.contains(k) && (k.len() == 1 || KEYS.contains(&k.to_lowercase().as_str())));
        if (n == "pressed" || n == "tapped" || bare) && !self.peek().map_or(false, |t| t.is("(")) {
            let k = match self.peek() {
                Some(Tok::Id(k)) => k.clone(),
                Some(Tok::Str(k)) => k.clone(),
                Some(Tok::Num(v)) => format!("{}", v),
                _ => return Err(dg(self.ln, "Write which key after `pressed`.", "like: if pressed left, x = x - 5").hl("pressed")),
            };
            let named = KEYS;
            let one_char = k.chars().count() == 1 && k.chars().all(|c| c.is_ascii_alphanumeric());
            if !one_char && !named.contains(&k.to_lowercase().as_str()) {
                let d = dg(self.ln, format!("`{}` isn't a key I know.", k), "use a letter, a digit, or: left, right, up, down, space, enter, escape, shift").hl(&k);
                let other = match k.to_lowercase().as_str() { "spacebar" | "spacekey" => "space", "return" => "enter", "esc" => "escape", "arrowleft" | "leftarrow" | "left_arrow" => "left", "arrowright" | "rightarrow" | "right_arrow" => "right", "arrowup" | "uparrow" | "up_arrow" => "up", "arrowdown" | "downarrow" | "down_arrow" => "down", "control" => "ctrl", "mouse" | "mousebutton" => "click", _ => "" };
                if !other.is_empty() {
                    return Err(Diag { fix: format!("Lakerek calls it `{}`.", other), ..d }.swap(other));
                }
                return Err(match suggest(&k, named.iter().copied()) {
                    Some(s) => d.swap(&s),
                    None => d,
                });
            }
            self.p += 1;
            return Ok(Expr::Call(n, vec![Expr::Str(k)]));
        }
        if n == "read_things" || n == "read_thing" || n == "read_csv" {
            let like = if n == "read_csv" { "like: cakes = read_csv(cake, load(\"cakes.csv\"))" } else if n == "read_things" { "like: cakes = read_things(cake, load(\"cakes.txt\"))" } else { "like: c = read_thing(cake, answer)" };
            let bad = |ln: usize| dg(ln, format!("`{}` needs one of your things, then the text to read.", n), like).hl(&n);
            let br = self.sym("(");
            let t = match self.peek() {
                Some(Tok::Id(t)) if self.funcs.contains_key(&t.to_lowercase()) => t.to_lowercase(),
                Some(Tok::Id(t)) if !self.known.contains(t) && self.p + 1 < self.t.len() && self.t[self.p + 1].is(",") => {
                    let t = t.clone();
                    let d = dg(self.ln, format!("There's no thing called `{}`.", t), format!("make it first, like:  thing {} has name, price", t)).hl(&t);
                    return Err(match suggest(&t, self.funcs.keys().map(|k| k.as_str())) {
                        Some(s) => d.swap(&s),
                        None => d,
                    });
                }
                _ => return Err(bad(self.ln)),
            };
            self.p += 1;
            if !self.sym(",") {
                return Err(bad(self.ln));
            }
            let from = self.expr()?;
            if br && !self.sym(")") {
                return Err(dg(self.ln, "A `(` is never closed.", "add a `)` at the end.").hl(&n));
            }
            return Ok(Expr::Call(n, vec![Expr::Str(t), from]));
        }
        if n == "together" {
            let bad = |ln: usize| dg(ln, "`together` needs one of your functions, then a list.", "like: results = together(square, numbers)").hl("together");
            let br = self.sym("(");
            let f = match self.peek() {
                Some(Tok::Id(f)) if self.funcs.contains_key(&f.to_lowercase()) => f.to_lowercase(),
                _ => return Err(bad(self.ln)),
            };
            self.p += 1;
            if !self.sym(",") {
                return Err(bad(self.ln));
            }
            let list = self.expr()?;
            if br && !self.sym(")") {
                return Err(dg(self.ln, "A `(` is never closed.", "add a `)` at the end.").hl("together"));
            }
            return Ok(Expr::Call(n, vec![Expr::Str(f), list]));
        }
        let draw = shape_arity(&n).is_some() || ["window", "camera", "spin", "light", "fog", "camera_follow", "image", "image_turned", "image_frame", "float_text"].contains(&n.as_str());
        let bracketed = self.peek().map_or(false, |t| t.is("("));
        if self.sym("(") {
            args = self.args(&n)?;
        } else if self.p == 1 && ["float_text", "music", "play_file", "notice"].contains(&n.as_str()) {
            // float_text x y "+10" "yellow"
            self.juxt += 1;
            while !self.at_stop() {
                let a = self.add();
                if a.is_err() {
                    self.juxt -= 1;
                }
                args.push(a?);
                self.sym(",");
            }
            self.juxt -= 1;
        } else if arity < 0 {
            while !self.at_stop() {
                args.push(self.expr()?);
                if !self.sym(",") {
                    break;
                }
            }
        } else {
            let space = ["camera", "spin", "light", "ball", "block", "cone", "tube"].contains(&n.as_str());
            // a shape's inputs read the old way (2 -1 is a sum), unless that leaves too few of them
            if draw && !space && arity >= 2 {
                let (p, j) = (self.p, self.juxt);
                self.juxt += 1;
                let mut k = 0;
                while k < arity && !self.at_stop() && self.add().is_ok() {
                    k += 1;
                    self.sym(",");
                }
                (self.p, self.juxt) = (p, j);
                self.split = k < arity;
            }
            let was = self.split;
            self.split |= space;
            // these start a line and give nothing back, so the rest of the line is their last input:  refuse 400 "Too many: " + n
            let whole = self.p == 1 && (self.line || ["save", "append", "refuse", "share", "say", "send_email", "fail", "log", "log_warning", "log_problem", "log_to", "give_cookie", "pipe_put", "put_first", "put_at", "put_sorted", "add_once", "make_folder", "delete_file"].contains(&plain(&n)) || self.p == 1 && work::word(&n).map_or(false, |w| w.2 == '-'));
            if arity >= 2 {
                self.juxt += 1;
            }
            for i in 0..arity {
                if (n == "ask" || n == "input" || n == "int.input" || i > 0 || sugar::sig_of(&n, false).map_or(false, |s| s.iter().all(|x| x.1.is_some()))) && self.at_stop() && !self.peek().map_or(false, |t| t.is(",")) {
                    break;
                }
                if i > 0 {
                    self.sym(",");
                }
                let a = if draw {
                    self.add()
                } else if whole && (i + 1 == arity || self.commas_left() == (arity - 1 - i) as usize) {
                    let j = std::mem::replace(&mut self.juxt, 0);
                    let a = self.expr();
                    self.juxt = j;
                    a
                } else {
                    self.unary()
                };
                if a.is_err() && arity >= 2 {
                    self.juxt = self.juxt.saturating_sub(1);
                }
                args.push(a?);
            }
            if arity >= 2 {
                self.juxt = self.juxt.saturating_sub(1);
            }
            self.split = was && space;
        }
        // the colour at the end of a shape: circle 200 100 20 yellow
        if !bracketed && shape_arity(&n) == Some(args.len()) {
            if self.peek().map_or(false, |x| x.is(",")) && matches!(self.t.get(self.p + 1), Some(Tok::Str(_))) | self.t.get(self.p + 1).and_then(|x| x.id()).map_or(false, |c| COLOURS.contains(&c)) {
                self.p += 1;
            }
            match self.peek() {
                Some(Tok::Id(c)) if COLOURS.contains(&c.as_str()) => {
                    args.push(Expr::Str(c.clone()));
                    self.p += 1;
                }
                Some(Tok::Str(c)) => {
                    args.push(Expr::Str(c.clone()));
                    self.p += 1;
                }
                // circle p.x p.y 15 p.tint
                Some(Tok::Id(c)) if self.known.contains(c) || self.funcs.contains_key(c) || (builtin(c).is_some() && self.t.get(self.p + 1).map_or(false, |x| x.is("("))) => {
                    self.juxt += 1;
                    let a = self.unary();
                    self.juxt -= 1;
                    args.push(a?);
                }
                Some(Tok::Id(c)) if args.len() > 0 => {
                    let c = c.clone();
                    let d = dg(self.ln, format!("`{}` isn't a colour I know.", c), "use one of: red, green, blue, yellow, orange, purple, pink, white, black, gray, cyan, brown").hl(&c);
                    return Err(match suggest(&c, COLOURS.iter().copied()) {
                        Some(s) => d.swap(&s),
                        None => d,
                    });
                }
                _ => {}
            }
        }
        if !bracketed && n == "window" && args.len() == 2 {
            if let Some(Tok::Str(t)) = self.peek() {
                args.push(Expr::Str(t.clone()));
                self.p += 1;
            }
        }
        if let Some(f) = native::find(&n).filter(|f| builtin(&n).is_none() && !f.why_not.is_empty()) {
            let (short, js) = native::FILES.with(|x| x.borrow().get(f.file).map_or((String::new(), false), |x| (x.path.file_name().map_or(String::new(), |x| x.to_string_lossy().into()), x.lang == "js")));
            return Err(dg(self.ln, format!("`{}` in {} {}.", f.name, short, f.why_not), if js { "Lakerek can hand over numbers, true/false, text and lists of them." } else { "Lakerek can hand over numbers, true/false, text and lists of numbers. In C, a list is written: double *nums, int how_many" }).hl(&n));
        }
        if self.funcs.contains_key(&n) {
            args = self.fill_in(&n, args, false)?;
        }
        let ok = match arity {
            -1 => true,
            _ if n == "ask" || n == "input" || n == "int.input" => args.len() <= 1,
            _ if (n == "min" || n == "max") && builtin(&n).is_some() && args.len() > 2 => {
                // max(3, 9, 5)  is the biggest of them all
                let mut all = args.into_iter();
                let first = all.next().unwrap();
                return Ok(all.fold(first, |a, x| Expr::Call(n.clone(), vec![a, x])));
            }
            _ if n == "round" => args.len() == 1 || args.len() == 2, // round(price, 2)
            _ if n == "window" => args.len() == 2 || args.len() == 3,
            // the last one is a secret key, for servers that ask for one
            _ if n == "fetch" => args.len() == 1 || args.len() == 2,
            _ if n == "send" => args.len() == 2 || args.len() == 3,
            _ if shape_arity(&n).is_some() => args.len() == arity as usize || args.len() == arity as usize + 1,
            a => args.len() == a as usize,
        };
        if !ok {
            let want = if arity == 1 { "1 input".to_string() } else { format!("{} inputs", arity) };
            let fix = if let Some(l) = lib_like(&n) { format!("write it like: {}", l) } else if builtin(&n).is_some() { format!("write it like: {}", example(&n)) } else { format!("give it {}.", want) };
            return Err(dg(self.ln, format!("`{}` needs {} but got {}.", n, want, args.len()), fix).hl(&n));
        }
        // changed(score): each place it's written remembers its own last value
        if n == "changed" && builtin(&n).is_some() {
            args.push(Expr::Num((self.ln * 1000 + self.p) as f64));
        }
        // pad(7, 3): some easy words take anything, and turn it into text
        LIB.with(|l| {
            if let Some(f) = l.borrow().texty.get(&n) {
                for (a, _) in args.iter_mut().zip(f).filter(|x| *x.1) {
                    if !matches!(a, Expr::Str(_)) {
                        *a = Expr::Call("text".into(), vec![std::mem::replace(a, Expr::Num(0.0))]);
                    }
                }
            }
        });
        Ok(Expr::Call(n, args))
    }
}

// ----------------------------------------------------------------- statement parser

enum End {
    Eof,
    End(Option<String>, usize),
    Else(Option<Expr>, usize),
    Case(Option<Vec<Expr>>, Option<S>, usize), // is ... / otherwise (None)
    Fails(usize),                              // if it fails
}

struct P {
    lines: Vec<(usize, Vec<Tok>)>,
    i: usize,
    funcs: HashMap<String, usize>,
    known: HashSet<String>,
    imports: HashSet<String>,
    defs: Vec<Func>,
    depth: usize,
    loops: usize,
    one_line: bool, // the one line of  function area w h = w * h
    in_func: bool,
    in_page: bool, // between  page  and  end page,  and not in a button
    timers: Vec<St>, // `every 2 seconds`: when each one starts counting
    fixed: HashMap<String, usize>,           // name -> the line that fixes it
    things: HashMap<String, Vec<String>>,    // thing name -> its parts
    live: HashMap<usize, String>,            // the line of each  live scores = []  -> its name
    saved: HashMap<usize, String>,           // the line of each  saved best = 0  -> its name
}

fn never_ends(what: &str, ln: usize) -> Diag {
    dg(ln, format!("This `{}` never ends.", what), format!("add a line with  end {}  after the lines that belong to it.", what)).hl(what).stop()
}
fn wrong_end(w: &str, what: &str, l: usize, ln: usize) -> Diag {
    dg(l, format!("`end {}` doesn't match the `{}` on line {}.", w, what, ln), format!("write  end {}", what)).hl(&format!("end {}", w)).swap(&format!("end {}", what)).stop()
}
fn stray_part(e: &End) -> Diag {
    match e {
        End::Case(Some(_), _, l) => dg(*l, "`is` only works inside a `check` block.", "like:  check day   then   is 1, print(\"monday\")   then   end check").hl("is"),
        End::Case(None, _, l) => dg(*l, "`otherwise` only works inside a `check` block.", "put it after the  is  lines of a check.").hl("otherwise"),
        End::Fails(l) => dg(*l, "`if it fails` only works inside a `try` block.", "like:  try   then the lines   then   if it fails   then   end try").hl("if").stop(),
        _ => dg(0, "", ""),
    }
}
// return, or loopend outside a loop of its own, can't jump out of a try block
fn bad_jump(b: &[St], in_loop: bool) -> Option<(usize, &'static str)> {
    for st in b {
        let r = match &st.s {
            S::Return(_) => Some((st.line, "return")),
            S::Break(_) if !in_loop => Some((st.line, "loopend")),
            S::Skip(_) if !in_loop => Some((st.line, "skip")),
            S::If(arms, els) => arms.iter().find_map(|a| bad_jump(&a.2, in_loop)).or_else(|| els.as_ref().and_then(|e| bad_jump(e, in_loop))),
            S::Loop(_, body) => bad_jump(body, true),
            S::Ui(_, body) => bad_jump(body, false),
            S::Try(a, c) => bad_jump(a, in_loop).or_else(|| bad_jump(c, in_loop)),
            _ => None,
        };
        if r.is_some() {
            return r;
        }
    }
    None
}
// needs / promise go at the top of a function, always at the top of a loop
fn misplaced(b: &[St], place: u8) -> R<()> {
    let mut top = true;
    for st in b {
        let bad = |w: &str, at: &str, ex: &str| Err(dg(st.line, format!("`{}` goes at the top of {}, before the other lines.", w, at), format!("move it up, like:\n      {}", ex)).hl(w));
        match &st.s {
            S::Needs(_) if place != 0 || !top => return bad("needs", "a function", "function half n =\n        needs n > 0"),
            S::Promise(_) if place != 0 || !top => return bad("promise", "a function", "function half n =\n        promise result * 2 = n"),
            S::Always(_) if place != 1 || !top => return bad("always", "a loop", "loop n\n        always total >= 0"),
            S::Shrinks(_) if place == 2 || !top => return bad("shrinks", "a function or a loop", "loop\n        shrinks n - i"),
            S::Needs(_) | S::Promise(_) | S::Always(_) | S::Shrinks(_) => {}
            s => {
                top = false;
                match s {
                    S::If(arms, els) => {
                        for a in arms {
                            misplaced(&a.2, 2)?;
                        }
                        if let Some(e) = els {
                            misplaced(e, 2)?;
                        }
                    }
                    S::Loop(_, b) => misplaced(b, 1)?,
                    S::Ui(_, b) => misplaced(b, 2)?,
                    S::Try(a, c) => {
                        misplaced(a, 2)?;
                        misplaced(c, 2)?;
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(())
}
fn stray_else(l: usize) -> Diag {
    dg(l, "`else` needs an `if` block above it.", "add an  if  line above, or delete this line.").hl("else").stop()
}

// every 2 seconds   ->  where the number of seconds ends, and where a one-line action starts
// works out the places in  grid[pick(nums)][random(1, 3)]  that could come out different a second time
fn hold_places(p: Expr, ln: usize, first: &mut Vec<St>) -> Expr {
    match p {
        Expr::Index(o, i) => {
            let o = hold_places(*o, ln, first);
            let mut calls = false;
            prove::walk(&i, &mut |x| calls |= matches!(x, Expr::Call(n, _) if !["length", "floor", "round", "abs", "min", "max", "text", "number", "lower", "upper"].contains(&n.as_str())));
            if !calls {
                return Expr::Index(b(o), i);
            }
            let name = format!("at__{}_{}", ln, first.len() + 1);
            first.push(St { line: ln, s: S::Assign(name.clone(), *i) });
            Expr::Index(b(o), b(Expr::Var(name)))
        }
        Expr::Dot(o, f, x) => Expr::Dot(b(hold_places(*o, ln, first)), f, x),
        p => p,
    }
}
fn every_line(t: &[Tok]) -> Option<(usize, Option<usize>)> {
    let e = t.iter().position(|x| matches!(x.id(), Some("seconds") | Some("second")))?;
    if e < 1 || (e + 1 < t.len() && !t[e + 1].is(",")) {
        return None;
    }
    Some((e, if e + 1 < t.len() { Some(e + 2) } else { None }))
}

impl P {
    // what comes after `loop`: how many times (or which list), and a line to put first in the loop
    fn loop_head(&self, t: &[Tok], ln: usize) -> R<(Option<Expr>, Option<S>)> {
        if t.len() == 1 {
            return Ok((None, None));
        }
        let word = |k: usize| t.get(k).and_then(|x| x.id());
        // loop while lives > 0    loop until done
        if let (Some(w @ ("while" | "until")), false) = (word(1), self.known.contains(word(1).unwrap_or(""))) {
            if t.len() < 3 {
                return Err(dg(ln, format!("Write a check after `loop {}`.", w), "like: loop while lives > 0").hl(w));
            }
            let c = self.expr_all(&t[2..], ln)?;
            return Ok((None, Some(S::Break(Some(if w == "while" { Expr::Not(b(c)) } else { c })))));
        }
        let Some(name) = word(1).map(String::from) else { return Ok((Some(self.expr_all(&t[1..], ln)?), None)) };
        // loop name in names
        if word(2) == Some("in") && t.len() > 3 {
            if name == "item" || name == "count" || self.funcs.contains_key(&name) {
                return Err(dg(ln, format!("`{}` is already a word Lakerek uses, so it can't be the name here.", name), format!("pick another name, like: my_{}", name)).hl(&name).stop());
            }
            let over = self.expr_all(&t[3..], ln)?;
            // proofs follow it as a plain variable
            return Ok((Some(over), Some(if proof_on() { S::Assign(name, Expr::Var("item".into())) } else { S::Name(name) })));
        }
        // the older way to count, for programs that have it: up, down to, and by
        if name == "from" && t.len() > 3 {
            return Err(dg(ln, "Give the number a name, so you can use it in the loop.", "like: loop 10 . In it, `count` is the number of the round").hl("from"));
        }
        if word(2) == Some("from") {
            let how = "it's easier like: loop 10 . In it, `count` is the number of the round";
            if name == "item" || name == "count" || self.funcs.contains_key(&name) {
                return Err(dg(ln, format!("`{}` is already a word Lakerek uses, so it can't be the name here.", name), format!("pick another name, like: my_{}", name)).hl(&name).stop());
            }
            let mut d = 0i32;
            let mut find = |from: usize, w: &str| {
                d = 0;
                (from..t.len()).find(|k| {
                    d += (t[*k].is("(") || t[*k].is("[") || t[*k].is("[i")) as i32 - (t[*k].is(")") || t[*k].is("]")) as i32;
                    d == 0 && t[*k].id() == Some(w)
                })
            };
            let Some(to) = find(3, "to").filter(|k| *k > 3 && k + 1 < t.len()) else {
                return Err(dg(ln, format!("Write where `{}` starts and where it stops.", name), how).hl("from"));
            };
            let by = find(to + 1, "by");
            let down = t[to - 1].id() == Some("down");
            if down && to == 4 || by.map_or(false, |k| k == to + 1 || k + 1 == t.len()) {
                return Err(dg(ln, "There's a number missing in this line.", how).hl("from"));
            }
            let from = self.expr_all(&t[3..to - down as usize], ln)?;
            let stop = self.expr_all(&t[to + 1..by.unwrap_or(t.len())], ln)?;
            let step = match by { Some(k) => self.expr_all(&t[k + 1..], ln)?, None => Expr::Num(1.0) };
            if let (Expr::Num(a), Expr::Num(z), false) = (&from, &stop, down) {
                if a > z {
                    return Err(dg(ln, format!("Counting from {} to {} goes down.", a, z), format!("write `down to`:  loop {} from {} down to {}", name, a, z)).hl("to").swap("down to"));
                }
            }
            if !proof_on() {
                return Ok((Some(Expr::Call("span__".into(), vec![from, stop, step])), Some(S::Span(name, down))));
            }
            // proofs follow it as a plain variable
            let (low, high) = if down { (stop, from.clone()) } else { (from.clone(), stop) };
            let mut times = Expr::Bin("-", b(high), b(low));
            let mut past = Expr::Var("count".into());
            if by.is_some() {
                times = Expr::Call("floor".into(), vec![Expr::Bin("/", b(times), b(step.clone()))]);
                past = Expr::Bin("*", b(past), b(step));
            }
            return Ok((Some(Expr::Bin("+", b(times), b(Expr::Num(1.0)))), Some(S::Assign(name, Expr::Bin(if down { "-" } else { "+" }, b(from), b(past))))));
        }
        Ok((Some(self.expr_all(&t[1..], ln)?), None))
    }
    fn expr_all(&self, t: &[Tok], ln: usize) -> R<Expr> { self.expr_line(t, ln, false) }
    fn expr_line(&self, t: &[Tok], ln: usize, line: bool) -> R<Expr> {
        let mut ep = EP { t, p: 0, ln, funcs: &self.funcs, imports: &self.imports, juxt: 0, split: false, percent: 0, known: &self.known, line };
        let e = ep.expr()?;
        if ep.p < t.len() {
            let s = t[ep.p].show();
            let fix = if t[ep.p].is("(") { "check the word before the bracket is spelled right." } else { "check this part of the line for a typo or a missing word." };
            if let Some(d) = no_page(t, ln).filter(|_| !self.funcs.contains_key(t[0].id().unwrap_or("")) && !self.known.contains(t[0].id().unwrap_or(""))) {
                return Err(d);
            }
            return Err(dg(ln, format!("I don't understand `{}` here.", s), fix).hl(&s));
        }
        Ok(e)
    }

    // the left side of an `=`, if it's something that can change
    fn place(&self, t: &[Tok], ln: usize) -> Option<Expr> {
        self.expr_all(t, ln).ok().filter(is_place)
    }

    fn simple(&mut self, t: &[Tok], ln: usize) -> R<S> {
        // if score == 0, text "Nothing yet"
        if matches!(t.get(1), Some(Tok::Str(_) | Tok::Tpl(_))) && t[0].id().map_or(false, |w| w != "text" && !self.funcs.contains_key(w) && !self.known.contains(w)) {
            if let Some(d) = no_page(t, ln) {
                return Err(d);
            }
        }
        if let Some(w) = self.page_word(t) {
            let after = if w == "tag" { !tag_opens(t) } else { matches!(w.as_str(), "button" | "on") && t.iter().any(|x| x.is(",")) || goes_to(t).is_some() };
            if PAGE_BLOCKS.contains(&w.as_str()) && !after {
                return Err(dg(ln, format!("`{}` needs its own lines here, not one line after a comma.", w), format!("put it on the next line, and finish it with  end {}", w)).hl(&w));
            }
            return self.page_part(&w, t, ln);
        }
        // names[2] = "Bo"  is the same as  names 2 = "Bo"
        if t.len() > 3 && t[0].id().is_some() && t[1].is("[i") {
            let mut d = 0;
            let end = (1..t.len()).find(|k| {
                d += if t[*k].is("[") || t[*k].is("[i") { 1 } else if t[*k].is("]") { -1 } else { 0 };
                d == 0
            });
            if let Some(e) = end.filter(|e| t.get(e + 1).map_or(false, |x| ["=", "+", "-", "*", "/"].iter().any(|o| x.is(o)))) {
                let mut u = t.to_vec();
                u[1] = Tok::Sym("(");
                u[e] = Tok::Sym(")");
                return self.simple(&u, ln);
            }
        }
        match t[0].id() {
            Some("loopend") => {
                if self.loops == 0 {
                    return Err(dg(ln, "`loopend` only works inside a loop.", "move it between  loop  and  end loop, or delete it.").hl("loopend"));
                }
                if t.len() == 1 {
                    return Ok(S::Break(None));
                }
                if t[1].id() != Some("if") || t.len() < 3 {
                    return Err(dg(ln, "Write `loopend` alone, or `loopend if` and a check.", "like: loopend if age = 20").hl("loopend"));
                }
                return Ok(S::Break(Some(self.expr_all(&t[2..], ln)?)));
            }
            Some("skip") if !self.funcs.contains_key("skip") && !self.known.contains("skip") => {
                if self.loops == 0 {
                    return Err(dg(ln, "`skip` only works inside a loop.", "it goes straight on to the next round: skip if age < 18").hl("skip"));
                }
                if t.len() == 1 {
                    return Ok(S::Skip(None));
                }
                if t[1].id() != Some("if") || t.len() < 3 {
                    return Err(dg(ln, "Write `skip` alone, or `skip if` and a check.", "like: skip if name = \"\"").hl("skip"));
                }
                return Ok(S::Skip(Some(self.expr_all(&t[2..], ln)?)));
            }
            Some("return") => {
                if !self.in_func {
                    return Err(dg(ln, "`return` only works inside a function.", "move it inside a function, or delete it.").hl("return"));
                }
                if t.len() == 1 {
                    return Ok(S::Return(None));
                }
                return Ok(S::Return(Some(self.expr_all(&t[1..], ln)?)));
            }
            Some("saved") if t.len() == 2 && t[1].id().is_some() && !self.known.contains("saved") && !self.funcs.contains_key("saved") => {
                let n = t[1].show();
                return Err(dg(ln, format!("`{}` needs a value to start with, for the first time the program runs.", n), format!("like: saved {} = 0   or   saved {} = []", n, n)).hl(&n).swap(&format!("{} = 0", n)));
            }
            Some("saved") if self.saved.contains_key(&ln) => {
                let n = self.saved[&ln].clone();
                if self.depth > 0 {
                    return Err(dg(ln, "`saved` goes in the main program, not inside loops, ifs or functions.", "move this line near the top of your file. Changing it works anywhere, without the word saved.").hl("saved"));
                }
                if let Some((&first, _)) = self.saved.iter().find(|(l, x)| **x == n && **l < ln) {
                    return Err(dg(ln, format!("`{}` was already made saved on line {}.", n, first), format!("to change it, leave out the word saved:  {} = ...", n)).hl("saved"));
                }
                if let Some((&first, _)) = self.live.iter().find(|(_, x)| **x == n) {
                    return Err(dg(ln, format!("`{}` is `live` on line {}, and that keeps it already.", n, first), "delete this line.").hl("saved"));
                }
                return Ok(match self.simple(&t[1..], ln)? {
                    S::Assign(n, e) => S::Live(n, e),
                    _ => return Err(dg(ln, "Write `saved`, a name, `=` and its first value.", "like: saved best = 0").hl("saved")),
                });
            }
            // saved 5 = 3   save best = 0
            Some("saved") if !self.known.contains("saved") && !self.funcs.contains_key("saved") && t.len() > 1 && !t[1].is("=") => {
                return Err(dg(ln, "Write `saved`, a name, `=` and its first value.", "like: saved best = 0").hl("saved"));
            }
            Some("save") if t.len() > 3 && t[1].id().is_some() && t[2].is("=") => {
                let n = t[1].show();
                return Err(dg(ln, format!("`save` puts text in a file. For a variable that's still there next time, write `saved`: saved {} = ...", n), "put `saved` in front the first time only. After that, change it as usual.").hl("save").swap("saved"));
            }
            Some("live") if t.len() == 2 && t[1].id().is_some() && !self.known.contains("live") && !self.funcs.contains_key("live") => {
                let n = t[1].show();
                return Err(dg(ln, format!("`{}` needs a value to start with.", n), format!("like: live {} = 0   or   live {} = []", n, n)).hl(&n).swap(&format!("{} = 0", n)));
            }
            Some("live") if self.live.contains_key(&ln) => {
                let n = self.live[&ln].clone();
                if self.depth > 0 {
                    return Err(dg(ln, "`live` goes in the main program, not inside loops, ifs or functions.", "move this line near the top of your file.").hl("live"));
                }
                if let Some((&first, _)) = self.live.iter().find(|(l, x)| **x == n && **l < ln) {
                    return Err(dg(ln, format!("`{}` was already made live on line {}.", n, first), format!("to change it, leave out the word live:  {} = ...", n)).hl(&n));
                }
                return Ok(match self.simple(&t[1..], ln)? {
                    S::Assign(n, e) => S::Live(n, e),
                    _ => return Err(dg(ln, "Write `live`, a name, `=` and its first value.", "like: live scores = []").hl("live")),
                });
            }
            Some("import") => {
                let bad = || dg(ln, "Write the library's name after `import`.", "like: import math   or   import numpy as np").hl("import");
                let mut k = 1;
                let mut module = String::new();
                loop {
                    match t.get(k).and_then(|x| x.id()) {
                        Some(n) => module.push_str(n),
                        None => return Err(bad()),
                    }
                    k += 1;
                    if t.get(k).map_or(false, |x| x.is(".")) {
                        module.push('.');
                        k += 1;
                    } else {
                        break;
                    }
                }
                let first = module.split('.').next().unwrap().to_lowercase();
                let alias = match t.get(k) {
                    None => first,
                    Some(x) if x.id().map(|s| s.to_lowercase()) == Some("as".into()) => match t.get(k + 1).and_then(|x| x.id()) {
                        Some(a) if t.len() == k + 2 => a.to_lowercase(),
                        _ => return Err(dg(ln, "Write a short name after `as`.", "like: import numpy as np").hl("as")),
                    },
                    Some(x) => return Err(dg(ln, format!("I didn't expect `{}` after the library name.", x.show()), "write just  import name  or  import name as short_name").hl(&x.show())),
                };
                if KEYWORDS.contains(&alias.as_str()) || self.funcs.contains_key(&alias) {
                    return Err(dg(ln, format!("`{}` is already a Lakerek word.", alias), format!("give it another name, like: import {} as my_{}", module, alias)));
                }
                return Ok(S::Import(module, alias));
            }
            Some("use") if t.len() > 1 => {
                return Err(dg(ln, "Lakerek uses `import` for Python libraries.", "write import instead of use.").hl("use").swap("import"));
            }
            Some("else") => return Err(stray_else(ln)),
            Some("end") => return Err(dg(ln, "`end` can't go here.", "put  end  on its own line.").hl("end")),
            Some("function") => {
                return Err(dg(ln, "Functions must be made on their own, not inside loops, ifs or other functions.", "move this function to the top of your file.").hl("function").stop())
            }
            Some("if") | Some("loop") | Some("check") | Some("try") => return Err(dg(ln, "This can't go after a comma.", "put it on its own line.").hl(t[0].id().unwrap())),
            Some("thing") => return Err(dg(ln, "Things must be made on their own, at the top of your file.", "move this line to the top.").hl("thing").stop()),
            Some("is") | Some("otherwise") => return Err(stray_part(&End::Case(if t[0].id() == Some("is") { Some(vec![]) } else { None }, None, ln))),
            Some("start") => {
                if t.len() < 2 {
                    return Err(dg(ln, "Write which of your functions to start.", "like: start download \"a.txt\"").hl("start"));
                }
                if let Some(n) = t[1].id().filter(|n| !reserved(n) && !self.funcs.contains_key(*n) && !self.known.contains(*n) && !t.get(2).map_or(false, |x| x.is("."))) {
                    let d = dg(ln, format!("There's no function called `{}` to start.", n), format!("make it first, like: function {} =", n)).hl(n);
                    return Err(match suggest(n, self.funcs.keys().map(|s| s.as_str())) { Some(s) => d.swap(&s), None => d });
                }
                return Ok(S::Start(self.expr_all(&t[1..], ln)?));
            }
            Some("wait") if t.len() == 3 && t[1].id().map_or(false, |w| w.eq_ignore_ascii_case("for")) && t[2].id().map_or(false, |w| w.eq_ignore_ascii_case("all")) => {
                return Ok(S::WaitAll);
            }
            Some("expect") => {
                if t.len() < 2 {
                    return Err(dg(ln, "Write what should be true after `expect`.", "like: expect total(list(1, 2)) = 3").hl("expect"));
                }
                return Ok(S::Expect(self.expr_all(&t[1..], ln)?));
            }
            // serve 8080 everyone
            Some("serve") if t.len() > 2 && t[t.len() - 1].id() == Some("everyone") && builtin("serve").is_some() => {
                let mut n = t.len() - 1;
                if n > 2 && t[n - 1].is(",") {
                    n -= 1;
                }
                return Ok(S::Do(Expr::Call("serve".into(), vec![self.expr_all(&t[1..n], ln)?, Expr::Str("everyone".into())])));
            }
            Some(w @ ("needs" | "promise" | "always" | "prove" | "shrinks")) if proof_on() => {
                if t.len() < 2 {
                    let (say, ex) = match w {
                        "needs" => ("what the inputs must be like", "needs n > 0"),
                        "promise" => ("what will always be true about the answer", "promise result >= 0"),
                        "always" => ("what's true at the start of every round", "always total >= 0"),
                        "shrinks" => ("the number that gets smaller every round", "shrinks n - i"),
                        _ => ("what's always true here", "prove x > 0"),
                    };
                    return Err(dg(ln, format!("Write {} after `{}`.", say, w), format!("like: {}", ex)).hl(w));
                }
                let e = self.expr_all(&t[1..], ln)?;
                return Ok(match w {
                    "needs" => S::Needs(e),
                    "promise" => S::Promise(e),
                    "always" => S::Always(e),
                    "shrinks" => S::Shrinks(e),
                    _ => S::Prove(e),
                });
            }
            Some("pause") => {
                if t.len() > 1 {
                    return Err(dg(ln, "Put `pause` on its own line.", "write just: pause").hl("pause"));
                }
                return Ok(S::Pause);
            }
            Some("fixed") => {
                let n = match (t.get(1).and_then(|x| x.id()), t.get(2)) {
                    (Some(n), Some(e)) if e.is("=") && t.len() > 3 => n.to_string(),
                    _ => return Err(dg(ln, "Write `fixed`, a name, `=` and its value.", "like: fixed speed = 5").hl("fixed")),
                };
                if reserved(&n) || self.funcs.contains_key(&n) {
                    return Err(dg(ln, format!("`{}` is a special Lakerek word, so it can't be a name.", n), format!("pick another name, like: my_{}", n)).hl(&n).swap(&format!("my_{}", n)));
                }
                if let Some(&first) = self.fixed.get(&n) {
                    if first != ln {
                        return Err(dg(ln, format!("`{}` was already fixed on line {}.", n, first), "a fixed value can only be made once.").hl(&n));
                    }
                }
                return Ok(S::Assign(n, self.expr_all(&t[3..], ln)?));
            }
            _ => {}
        }
        // score += 5   /   hero.health -= 10   /   nums i *= 2
        if let Some(k) = (1..t.len().saturating_sub(1)).find(|k| t[k + 1].is("=") && ["+", "-", "*", "/"].iter().any(|o| t[*k].is(o))) {
            if t[0].id().map_or(false, |n| !reserved(n) && !self.funcs.contains_key(n)) {
                if k + 2 >= t.len() {
                    return Err(dg(ln, format!("Put a value after `{}=`.", t[k].show()), format!("like: {} {}= 1", t[0].show(), t[k].show())));
                }
                // grid[2][3] += 1   /   hero.bag[1].count -= 1
                if let Some(p) = self.place(&t[..k], ln).filter(|p| matches!(set_place(p.clone(), Expr::Bool(true)), S::Put(..)) || t[1].is("[i") || t[1].is(".")) {
                    let op = ["+", "-", "*", "/"].into_iter().find(|o| t[k].is(o)).unwrap();
                    let v = self.expr_all(&t[k + 2..], ln)?;
                    // grid[random(1, 3)] += 1  has to pick its place once, not once to read and once more to write
                    let mut first = Vec::new();
                    let p = if proof_on() { p } else { hold_places(p, ln, &mut first) };
                    let change = set_place(p.clone(), Expr::Bin(op, b(p), b(v)));
                    if first.is_empty() {
                        return Ok(change);
                    }
                    first.push(St { line: ln, s: change });
                    return Ok(S::If(vec![(ln, Expr::Bool(true), first)], None));
                }
                // ages[pick(names)] += 1
                if k > 1 && !t[1].is(".") && !proof_on() {
                    let mut first = Vec::new();
                    let p = hold_places(Expr::Index(b(Expr::Var(t[0].id().unwrap().to_string())), b(self.expr_all(&t[1..k], ln)?)), ln, &mut first);
                    if !first.is_empty() {
                        let op = ["+", "-", "*", "/"].into_iter().find(|o| t[k].is(o)).unwrap();
                        let v = self.expr_all(&t[k + 2..], ln)?;
                        first.push(St { line: ln, s: set_place(p.clone(), Expr::Bin(op, b(p), b(v))) });
                        return Ok(S::If(vec![(ln, Expr::Bool(true), first)], None));
                    }
                }
                let mut long: Vec<Tok> = t[..k].to_vec();
                long.push(Tok::Sym("="));
                if k > 1 && !t[1].is(".") {
                    // the place in the list goes in brackets, so  nums i += 1  reads right
                    long.push(t[0].clone());
                    long.push(Tok::Sym("("));
                    long.extend(t[1..k].iter().cloned());
                    long.push(Tok::Sym(")"));
                } else {
                    long.extend(t[..k].iter().cloned());
                }
                long.push(t[k].clone());
                long.push(Tok::Sym("("));
                long.extend(t[k + 2..].iter().cloned());
                long.push(Tok::Sym(")"));
                return self.simple(&long, ln);
            }
        }
        // p.health = 90
        if t.len() >= 4 && t[1].is(".") && t[3].is("=") {
            if let (Some(n), Some(f)) = (t[0].id(), t[2].id()) {
                if t.len() == 4 {
                    return Err(dg(ln, "Put a value after `=`.", format!("like: {}.{} = 0", n, f)));
                }
                return Ok(S::SetField(n.to_string(), f.to_string(), self.expr_all(&t[4..], ln)?));
            }
        }
        if t.len() >= 2 && t[1].is("=") {
            if let Some(n) = t[0].id() {
                if !reserved(n) && self.funcs.contains_key(n) {
                    return Err(dg(ln, format!("`{}` is already the name of a function or thing, so it can't be a variable too.", n), format!("pick another name, like: my_{}", n))
                        .hl(n)
                        .swap(&format!("my_{}", n)));
                }
                if reserved(n) || self.funcs.contains_key(n) {
                    return Err(dg(ln, format!("`{}` is a special Lakerek word, so it can't be a variable name.", n), format!("pick another name, like: my_{}", n))
                        .hl(n)
                        .swap(&format!("my_{}", n)));
                }
                if t.len() == 2 {
                    return Err(dg(ln, format!("`{} =` needs a value after it.", n), format!("like: {} = 0", n)));
                }
                if let Some(&first) = self.fixed.get(n) {
                    return Err(dg(ln, format!("`{}` is fixed (line {}), so it can't change.", n, first), format!("if it needs to change, remove the word  fixed  on line {}.", first)).hl(n));
                }
                return Ok(S::Assign(n.to_string(), self.expr_all(&t[2..], ln)?));
            }
        }
        // names 2 = "Bo"
        if let Some(n) = t[0].id() {
            if let Some(eq) = { let mut d = 0; t.iter().position(|x| { d += if x.is("(") || x.is("[") || x.is("[i") { 1 } else if x.is(")") || x.is("]") { -1 } else { 0 }; d == 0 && x.is("=") }) } {
                if eq >= 2 && !reserved(n) && !self.funcs.contains_key(n) {
                    if eq + 1 >= t.len() {
                        return Err(dg(ln, "Put a value after `=`.", format!("like: {} 1 = \"Sam\"", n)));
                    }
                    // hero.bag[1].name = "sword"
                    if let Some(p @ S::Put(..)) = self.place(&t[..eq], ln).map(|p| set_place(p, Expr::Bool(true))) {
                        let S::Put(p, _) = p else { unreachable!() };
                        return Ok(S::Put(p, self.expr_all(&t[eq + 1..], ln)?));
                    }
                    if t[1].is(".") || t[1].is("[i") {
                        return Err(dg(ln, "I can't tell what to change on the left of the `=`.", "write a name, a part or a place in a list, like: hero.bag[1] = \"sword\"").hl(n));
                    }
                    let i = self.expr_all(&t[1..eq], ln)?;
                    return Ok(S::SetItem(n.to_string(), i, self.expr_all(&t[eq + 1..], ln)?));
                }
            }
        }
        // add "Jo" to names  /  remove "Jo" from names  /  add 50 to bill  /  take 50 from bill
        let takes = t[0].id() == Some("take") && t.len() > 3 && !t[1].is("=") && !t[1].is(".") && t.iter().rposition(|x| x.id() == Some("from")).map_or(false, |k| k > 1 && k + 1 < t.len());
        if matches!(t[0].id(), Some("add") | Some("remove")) && t.len() > 1 || takes {
            let (word, joint) = if t[0].id() == Some("add") { ("add", "to") } else { ("remove", "from") };
            // remove me from players when i leave
            let leaves = t.len() > 5 && ["when", "i", "leave"].iter().zip(&t[t.len() - 3..]).all(|(w, x)| x.id().map_or(false, |x| x.eq_ignore_ascii_case(w)));
            if leaves && word == "remove" {
                let t = &t[..t.len() - 3];
                if self.live.is_empty() {
                    return Err(dg(ln, "`when i leave` is for programs that share something, and this one doesn't.", "share the list first, like: live players = []").hl("when"));
                }
                let k = t.iter().rposition(|x| x.id() == Some("from")).filter(|k| *k > 1 && k + 1 < t.len());
                let Some(k) = k else { return Err(dg(ln, "Write what to remove, then `from`, then the list.", "like: remove me from players when i leave").hl("remove")) };
                return Ok(S::Leave(self.expr_all(&t[1..k], ln)?, self.expr_all(&t[k + 1..], ln)?));
            }
            let k = t.iter().rposition(|x| x.id() == Some(joint));
            let target = k.and_then(|k| if k + 2 == t.len() { t[k + 1].id() } else { None });
            match (k, target) {
                (Some(k), Some(name)) if k > 1 => {
                    let v = self.expr_all(&t[1..k], ln)?;
                    return Ok(if word == "add" { S::Add(v, name.to_string()) } else { S::Remove(v, name.to_string()) });
                }
                // add "sword" to hero.bag   /   add 5 to grid[2]
                (Some(k), None) if k > 1 && !proof_on() && self.place(&t[k + 1..], ln).is_some() => {
                    let v = self.expr_all(&t[1..k], ln)?;
                    return Ok(S::AddAt(v, self.place(&t[k + 1..], ln).unwrap(), word == "add"));
                }
                // the prover follows a list under another name (lists are shared, so it's the same list)
                (Some(k), None) if k > 1 && t.len() == k + 4 && t[k + 2].is(".") => {
                    let v = self.expr_all(&t[1..k], ln)?;
                    let o = self.expr_all(&t[k + 1..], ln)?;
                    let tmp = format!("list_{}", ln);
                    let two = vec![
                        St { line: ln, s: S::Assign(tmp.clone(), o) },
                        St { line: ln, s: if word == "add" { S::Add(v, tmp) } else { S::Remove(v, tmp) } },
                    ];
                    return Ok(S::If(vec![(ln, Expr::Bool(true), two)], None));
                }
                _ => {
                    return Err(dg(ln, format!("Write `{}`, then the thing, then `{}`, then the list's name.", word, joint), format!("like: {} \"Jo\" {} names", word, joint)).hl(word))
                }
            }
        }
        // sort players by item.score    /    sort players by item.score down
        if t[0].id() == Some("sort") && !t.get(1).map_or(false, |x| x.is("(")) {
            if let Some(k) = t.iter().position(|x| x.id() == Some("by")).filter(|k| *k > 1) {
                let down = t.len() > k + 2 && t[t.len() - 1].id() == Some("down") && !t[t.len() - 2].is("(");
                let key = &t[k + 1..t.len() - down as usize];
                if key.is_empty() {
                    return Err(dg(ln, "Write what to sort by after `by`.", "like: sort players by item.score").hl("by"));
                }
                // sort players by score     sort names by length
                let word = |s: &str| Tok::Id(s.to_string());
                let whole = match key {
                    [Tok::Id(p)] if ["length", "lower", "upper", "number", "abs"].contains(&p.as_str()) => vec![word(p), Tok::Sym("("), word("item"), Tok::Sym(")")],
                    [Tok::Id(p)] if p != "item" => vec![word("item"), Tok::Sym("."), word(p)],
                    _ => key.to_vec(),
                };
                return Ok(S::SortBy(self.expr_all(&t[1..k], ln)?, self.expr_all(&whole, ln)?, down));
            }
        }
        // a first word Lakerek has never seen is almost always a typo
        if let Some(w) = t[0].id() {
            let known = reserved(w) || self.funcs.contains_key(w) || self.known.contains(w) || w == "count" || w == "item";
            if !known {
                let d = dg(ln, format!("I don't know the word `{}`.", w), "").hl(w);
                if PROOF_WORDS[..5].contains(&w) {
                    return Err(Diag { fix: "it comes with the proof library: add this line at the top of the file:  import \"proof\"".into(), ..d });
                }
                if let Some(d) = no_page(t, ln) {
                    return Err(d);
                }
                if t.len() == 1 && (w == "stop" || w == "exit") {
                    return Err(if w == "stop" { Diag { fix: "to leave a loop, write  loopend .  To end the whole program, write  quit() .".into(), ..d }.swap("loopend") } else { Diag { fix: "to end the whole program, write  quit()".into(), ..d }.swap("quit()") });
                }
                if t.get(1).map_or(false, |x| x.is(".")) {
                    return Err(Diag { fix: format!("if it's a Python library, add this line at the top:  import {}", w), ..d });
                }
                let words: Vec<&str> = KEYWORDS.iter().copied().chain(all_builtins().map(|b| b.0)).chain(self.funcs.keys().map(|s| s.as_str())).chain(self.known.iter().map(|s| s.as_str()).filter(|s| !s.starts_with("lw_") && !s.starts_with("lt_"))).chain(lib_names().map(|s| -> &str { s })).chain(PAGE_BLOCKS.iter().chain(PAGE_WORDS).copied().filter(|_| page_on())).collect();
                return Err(match suggest(w, words.into_iter()) {
                    Some(s) => Diag { fix: format!("did you mean `{}`?", s), ..d }.swap(&s),
                    None => Diag { fix: format!("check the spelling. To make a variable, write:  {} = 0", w), ..d },
                });
            }
        }
        Ok(S::Do(self.expr_line(t, ln, !self.one_line)?))
    }

    // text, button... at the start of a line, in a program with a page
    fn page_word(&self, t: &[Tok]) -> Option<String> {
        let w = t[0].id().filter(|w| page_on() && (PAGE_BLOCKS.contains(w) || PAGE_WORDS.contains(w)) && (!self.funcs.contains_key(*w) || *w == "menu" && t.len() <= 2 && self.funcs["menu"] == 2))?;
        let own = t.get(1).map_or(false, |x| ["=", ".", "[i", "+", "-", "*", "/"].iter().any(|s| x.is(s)));
        // these are ordinary names too, so they only start a page line in front of a text
        let own = own || (["tag", "on", "set", "head", "style", "drawing"].contains(&w) && !matches!(t.get(1), Some(Tok::Str(_) | Tok::Tpl(_)))) || w == "tagline" || (w == "field" && t.len() < 3);
        if own { None } else { Some(w.to_string()) }
    }
    // one line of a page:  text "Score: {score}" big    button "Add one", score += 1
    fn page_part(&mut self, w: &str, t: &[Tok], ln: usize) -> R<S> {
        let kind = if w == "tag" && !tag_opens(t) { "tagline" } else { PAGE_BLOCKS.iter().chain(PAGE_WORDS).find(|k| **k == w).copied().unwrap() };
        // button "Shop" goes to "/shop"  is a link that looks like a button
        let link = goes_to(t).filter(|_| kind == "button");
        let without: Vec<Tok>;
        let (kind, t) = match link {
            Some(k) => {
                // button "Shop" big goes to "/shop"    the looks can stand on either side
                let a = (2..k).rev().take_while(|i| t[*i].id().map_or(false, |l| LOOKS.contains(&l) || ready(l) || COLOURS.contains(&l))).last().unwrap_or(k);
                without = t[..a].iter().chain(&t[k + 2..]).chain(&t[a..k]).cloned().collect();
                if k + 2 >= t.len() { return Err(dg(ln, "There's nothing after `goes to`.", "write where the button goes, like: button \"Shop now\" goes to \"/shop\"").hl("to")) }
                ("link", &without[..])
            }
            None => (kind, t),
        };
        let like = || if link.is_some() { "like: button \"Shop now\" goes to \"/shop\"".to_string() } else { format!("like: {}", page_like(w)) };
        let bad = |m: String| Err(dg(ln, m, like()).hl(w));
        if kind == "page" && (self.depth > 0 || self.in_func) {
            return bad("`page` goes in the main program, not inside something else.".into()).map_err(|d: Diag| d.stop());
        }
        let mut rest = &t[1..];
        // button "Add one", score += 1
        let mut after = None;
        if matches!(kind, "button" | "tagline" | "on") {
            let mut d = 0;
            if let Some(k) = rest.iter().position(|x| {
                d += if x.is("(") || x.is("[") || x.is("[i") { 1 } else if x.is(")") || x.is("]") { -1 } else { 0 };
                x.is(",") && d == 0
            }) {
                if k + 1 == rest.len() {
                    return Err(dg(ln, "There's nothing after the comma.", "write what the button does, like: button \"Add one\", score += 1").hl(","));
                }
                after = Some(&rest[k + 1..]);
                rest = &rest[..k];
            }
        }
        let mut look = Vec::new();
        if link.is_some() { look.push("button".to_string()) }
        let blank = matches!(kind, "section" | "menu" | "footer" | "gap");
        // card lift, glow   is fine too
        let no_commas: Vec<Tok>;
        if only_has_looks(kind) || blank {
            no_commas = rest.iter().filter(|x| !x.is(",")).cloned().collect();
            rest = &no_commas[..];
        }
        while rest.len() > 1 || rest.len() == 1 && (only_has_looks(kind) || blank) {
            match rest.last().and_then(|x| x.id()) {
                // after a finished value it can't be a variable:  text name big
                Some(l) if (LOOKS.contains(&l) || COLOURS.contains(&l) || (l == "hidden" && kind == "input") || (l == "wires" && kind == "model"))
                    && (!self.known.contains(l) || (matches!(&rest[rest.len() - 2], Tok::Str(_) | Tok::Tpl(_) | Tok::Num(_)) || rest[rest.len() - 2].is(")") || rest[rest.len() - 2].is("]")) && !matches!(kind, "slider" | "choose")) => look.push(l.to_string()),
                Some(l) if ready(l) && (only_has_looks(kind) || blank || !self.known.contains(l) && !self.funcs.contains_key(l)
                    || matches!(rest.get(rest.len().wrapping_sub(2)), Some(Tok::Str(_) | Tok::Tpl(_) | Tok::Num(_)))) => look.push(l.to_string()),
                Some(l) if only_has_looks(kind) && !self.known.contains(l) => {
                    let d = dg(ln, format!("I don't know the look `{}`.", l), "").hl(l);
                    return Err(match suggest(l, LOOKS.iter().copied().chain(READY.iter().map(|r| r.0)).chain(COLOURS.iter().copied())) {
                        Some(s) => Diag { fix: format!("did you mean `{}`?", s), ..d }.swap(&s),
                        None => Diag { fix: format!("after `{}` you can write looks, like: {} lift glow appear", w, w), ..d },
                    });
                }
                _ => break,
            }
            rest = &rest[..rest.len() - 1];
        }
        // the order they were written in
        let first = link.is_some() as usize;
        look[first..].reverse();
        let mut squares = None;
        if let Some(n) = rest.first().and_then(|x| x.id()).filter(|n| kind == "qr_code" && plain(n) == "qr_squares") {
            squares = Some(n.to_string());
            rest = &rest[1..];
        }
        let (mut bind, mut place) = (None, None);
        if ["input", "checkbox", "slider", "choose", "tabs", "robot_check", "field", "textbox", "date", "photo", "popup", "rate"].contains(&kind) {
            let far = rest.get(1).map_or(false, |x| x.is(".") || matches!(x, Tok::Sym("[i")));
            match rest.first().and_then(|x| x.id()) {
                Some(n) if far && kind != "robot_check" && (!reserved(n) || n == "item" || n == "me") => {
                    // job.done     prices["boat"]     grid[2][3].name
                    let mut k = 1;
                    while k < rest.len() {
                        if rest[k].is(".") && rest.get(k + 1).map_or(false, |x| x.id().is_some()) {
                            k += 2;
                        } else if matches!(rest[k], Tok::Sym("[i")) {
                            let mut d = 0;
                            while k < rest.len() {
                                d += (rest[k].is("[") || matches!(rest[k], Tok::Sym("[i"))) as i32 - rest[k].is("]") as i32;
                                k += 1;
                                if d == 0 {
                                    break;
                                }
                            }
                        } else {
                            break;
                        }
                    }
                    place = Some(self.expr_all(&rest[..k], ln)?);
                    rest = &rest[k - 1..];
                }
                Some(n) if !reserved(n) && !self.funcs.contains_key(n) => bind = Some(n.to_string()),
                _ => return bad(format!("`{}` needs one of your variables, to put the answer in.", w)),
            }
            rest = &rest[1..];
        }
        let mut args = Vec::new();
        if !rest.is_empty() {
            let mut ep = EP { t: rest, p: 0, ln, funcs: &self.funcs, imports: &self.imports, juxt: 0, split: false, percent: 0, known: &self.known, line: false };
            let side = ["theme", "slider", "choose", "picture", "link", "chart", "table", "stars", "slides", "countdown", "video", "pie_chart", "line_chart", "tracker", "before_after", "qr_code", "progress", "tabs", "model", "app", "page", "tagline", "tag", "set", "field"].contains(&kind);
            while ep.p < rest.len() {
                if side {
                    ep.juxt = 1;
                }
                if kind == "set" && args.len() == 1 {
                    ep.juxt = 0;
                    args.push(ep.expr()?);
                    continue;
                }
                args.push(if side { ep.add()? } else { ep.expr()? });
                if !ep.sym(",") && !side {
                    break;
                }
            }
            if ep.p < rest.len() {
                let s = rest[ep.p].show();
                // text "hi" apear
                if let Some(l) = rest[ep.p].id().filter(|_| ep.p + 1 == rest.len()).and_then(|l| suggest(l, LOOKS.iter().copied().chain(READY.iter().map(|r| r.0)).chain(COLOURS.iter().copied()))) {
                    return Err(dg(ln, format!("I don't know the look `{}`.", s), format!("did you mean `{}`?", l)).hl(&s).swap(&l));
                }
                return Err(dg(ln, format!("I didn't expect `{}` here.", s), like()).hl(&s));
            }
        }
        let (least, most) = match kind {
            "page" => (0, 2),
            "tag" | "on" | "head" | "style" | "drawing" => (1, 1),
            "set" => (2, 2),
            "tagline" | "field" => (1, 2),
            "input" | "checkbox" | "textbox" | "date" | "photo" | "popup" | "rate" => (0, 1),
            "fold" => (1, 1),
            "stars" | "slides" | "countdown" | "video" => (1, 2),
            "row" | "column" | "card" | "gap" | "hero" | "footer" => (0, 0),
            "grid" | "section" | "menu" => (0, 1),
            "button" | "title" | "robot_check" => (1, 1),
            "theme" => (1, 3),
            "tabs" => (1, 2),
            "model" => (1, 4),
            "slider" => (2, 3),
            "choose" | "table" => (1, 2),
            "picture" | "link" | "app" => (2, 2),
            "chart" | "pie_chart" | "line_chart" => (1, 3),
            "tracker" => (2, 3),
            "qr_code" => (1, 2),
            "before_after" => (3, 3),
            "progress" => (2, 3),
            _ => (1, usize::MAX),
        };
        if args.len() < least || args.len() > most {
            return bad(match kind {
                "picture" => "`picture` needs the picture, then words that describe it for people who can't see it.".into(),
                "link" => "`link` needs the words to show, then the address to go to.".into(),
                "chart" => "`chart` needs a list of numbers, then a list of names if you like, then a title if you like.".into(),
                "pie_chart" | "line_chart" => format!("`{}` needs a list of numbers, then a list of names if you like, then a title if you like.", kind),
                "tracker" => "`tracker` needs a list of steps, then the number of the step it's at now.".into(),
                "before_after" => "`before_after` needs two pictures, then words that describe them for people who can't see them.".into(),
                "table" => "`table` needs a list, then the parts to show if you don't want them all.".into(),
                "progress" => "`progress` needs how far it is, then the number that means finished.".into(),
                "slider" => "`slider` needs a variable, the smallest number and the biggest number.".into(),
                "choose" => "`choose` needs a variable, then a list to pick from.".into(),
                "tabs" => "`tabs` needs a variable, then a list of places to go.".into(),
                "model" => "`model` needs a .glb file (or a list of triangles), then words that describe it, then a colour if you like.".into(),
                "app" => "`app` needs the app's name, then a picture for its icon.".into(),
                "robot_check" => "`robot_check` needs a variable for the answer, then the site key Cloudflare gave you.".into(),
                _ if args.len() > most => format!("`{}` has too much after it.", w),
                _ => format!("`{}` needs something after it.", w),
            });
        }
        if let Some(n) = squares {
            let t = args.remove(0);
            args.insert(0, Expr::Call(n, vec![t]));
        }
        let ui = Ui { kind, args, look, bind, place };
        if let Some(a) = after {
            let s = self.simple(a, ln)?;
            let body = vec![St { line: ln, s }];
            if let Some((l, j)) = bad_jump(&body, false) {
                return Err(dg(l, format!("`{}` can't be used in a button.", j), "write what the button changes, like: score += 1").hl(j));
            }
            return Ok(S::Ui(ui, body));
        }
        if !PAGE_BLOCKS.contains(&kind) {
            return Ok(S::Ui(ui, Vec::new()));
        }
        let saved = std::mem::replace(&mut self.loops, 0);
        let was = std::mem::replace(&mut self.in_page, !matches!(kind, "button" | "on") && !self.in_func);
        self.depth += 1;
        let (body, end) = self.block()?;
        self.depth -= 1;
        self.loops = saved;
        self.in_page = was;
        match end {
            End::End(None, _) => {}
            End::End(Some(e), _) if e == w => {}
            End::End(Some(e), l) => return Err(wrong_end(&e, w, l, ln)),
            End::Else(_, l) => return Err(stray_else(l)),
            e @ (End::Case(..) | End::Fails(_)) => return Err(stray_part(&e)),
            End::Eof => return Err(never_ends(w, ln)),
        }
        if let Some((l, j)) = bad_jump(&body, false) {
            return Err(dg(l, format!("`{}` can't jump out of a `{}`.", j, w), format!("move it after  end {}.", w)).hl(j));
        }
        Ok(S::Ui(ui, body))
    }

    // is 5   is 1 to 5   is over 90   is < 3   is mood.happy
    fn case_val(&self, t: &[Tok], ln: usize) -> R<Expr> {
        let mut d = 0i32;
        let to = t.iter().position(|x| {
            d += (x.is("(") || x.is("[") || x.is("[i")) as i32 - (x.is(")") || x.is("]")) as i32;
            d == 0 && x.id() == Some("to")
        });
        if let Some(k) = to.filter(|k| *k > 0 && *k + 1 < t.len() && !self.known.contains("to")) {
            return Ok(Expr::Call("case_range__".into(), vec![self.expr_all(&t[..k], ln)?, self.expr_all(&t[k + 1..], ln)?]));
        }
        let word = |w: &str| t[0].id() == Some(w) && !self.known.contains(w) && t.len() > 1;
        let op = ["<=", ">=", "!=", "<", ">"].into_iter().find(|s| t[0].is(s)).or(if word("over") { Some(">") } else if word("under") { Some("<") } else { None });
        if let Some(op) = op.filter(|_| t.len() > 1) {
            return Ok(Expr::Call("case_cmp__".into(), vec![Expr::Str(op.into()), self.expr_all(&t[1..], ln)?]));
        }
        let e = self.expr_all(t, ln)?;
        if let (3, Some(n), Expr::Str(_)) = (t.len(), t[0].id(), &e) {
            if t[1].is(".") && sugar::choice_list(n).is_some() {
                return Ok(Expr::Call("case_pick__".into(), vec![Expr::Str(n.into()), e]));
            }
        }
        Ok(e)
    }
    fn block(&mut self) -> R<(Vec<St>, End)> {
        let mut out = Vec::new();
        while self.i < self.lines.len() {
            let (ln, t) = self.lines[self.i].clone();
            self.i += 1;
            if t.is_empty() {
                continue;
            }
            if let Some(w) = self.page_word(&t) {
                let s = self.page_part(&w, &t, ln)?;
                out.push(St { line: ln, s });
                continue;
            }
            match t[0].id() {
                Some("end") => {
                    let w = t.get(1).and_then(|x| x.id()).map(String::from);
                    let page_end = page_on() && w.as_deref().map_or(false, |w| PAGE_BLOCKS.contains(&w));
                    if t.len() > 2 || (t.len() == 2 && !page_end && !matches!(w.as_deref(), Some("if") | Some("loop") | Some("function") | Some("check") | Some("try") | Some("every"))) {
                        let typo = w.as_deref().and_then(|w| suggest(w, ["if", "loop", "function", "check", "try", "every"].into_iter()));
                        let d = dg(ln, "After `end`, write what you're ending.", "write  end if,  end loop,  end function,  end check  or  end try").hl("end").stop();
                        return Err(match (typo, w) {
                            (Some(s), Some(w)) => d.hl(&w).swap(&s),
                            _ => d,
                        });
                    }
                    return Ok((out, End::End(w, ln)));
                }
                Some("else") => {
                    if t.len() == 1 {
                        return Ok((out, End::Else(None, ln)));
                    }
                    if t[1].id() == Some("if") && t.len() > 2 {
                        let c = self.expr_all(&t[2..], ln)?;
                        return Ok((out, End::Else(Some(c), ln)));
                    }
                    return Err(dg(ln, "Write `else` alone, or `else if` and a check.", "like: else if age < 20").hl("else").stop());
                }
                Some("if") if t.len() == 3 && t[1].id() == Some("it") && t[2].id() == Some("fails") => {
                    return Ok((out, End::Fails(ln)));
                }
                Some("is") | Some("otherwise") => {
                    let is = t[0].id() == Some("is");
                    // split off a one-line action after the first comma outside brackets
                    let mut depth = 0i32;
                    let mut comma = None;
                    for (k, x) in t.iter().enumerate().skip(1) {
                        if x.is("(") {
                            depth += 1;
                        } else if x.is(")") {
                            depth -= 1;
                        } else if x.is(",") && depth == 0 {
                            comma = Some(k);
                            break;
                        }
                    }
                    let head = &t[1..comma.unwrap_or(t.len())];
                    let tail = match comma {
                        Some(k) if k + 1 < t.len() => Some(self.simple(&t[k + 1..], ln)?),
                        Some(_) => return Err(dg(ln, "There's nothing after the comma.", "write what to do, like: is 1, print(\"monday\")").hl(",")),
                        // otherwise print("no")
                        None if !is && !head.is_empty() => Some(self.simple(head, ln)?),
                        None => None,
                    };
                    let head = if !is && comma.is_none() { &head[..0] } else { head };
                    if !is {
                        if !head.is_empty() {
                            return Err(dg(ln, "Write `otherwise` alone on its line.", "like: otherwise, print(\"something else\")").hl("otherwise").stop());
                        }
                        return Ok((out, End::Case(None, tail, ln)));
                    }
                    if head.is_empty() {
                        return Err(dg(ln, "Write what to match after `is`.", "like: is 1   or   is \"red\" or \"blue\"").hl("is").stop());
                    }
                    let mut vals = Vec::new();
                    let mut st = 0;
                    for k in 0..=head.len() {
                        if k == head.len() || head[k].id() == Some("or") {
                            if k == st {
                                return Err(dg(ln, "Something is missing next to `or`.", "like: is 1 or 2").hl("or").stop());
                            }
                            vals.push(self.case_val(&head[st..k], ln)?);
                            st = k + 1;
                        }
                    }
                    return Ok((out, End::Case(Some(vals), tail, ln)));
                }
                Some("check") => {
                    if t.len() == 1 {
                        return Err(dg(ln, "`check` needs something to check.", "like: check day").hl("check").stop());
                    }
                    let subj = self.expr_all(&t[1..], ln)?;
                    if let Expr::Var(n) = &subj {
                        if !self.known.contains(n) && !matches!(n.as_str(), "count" | "item" | "problem" | "me") {
                            let d = dg(ln, format!("`{}` is used here, but it was never given a value.", n), format!("give it a value on a line above, like:  {} = 0", n)).hl(n);
                            return Err(match suggest(n, self.known.iter().map(|s| s.as_str())) { Some(s) => Diag { fix: format!("did you mean `{}`?", s), ..d }.swap(&s), None => d });
                        }
                    }
                    self.depth += 1;
                    let (pre, mut end) = self.block()?;
                    if let Some(f) = pre.first() {
                        return Err(dg(f.line, "Inside `check`, start with an `is` line.", "like:  is 1, print(\"monday\")").stop());
                    }
                    let (key, keep) = match &subj {
                        Expr::Var(_) => (subj.clone(), None),
                        _ => {
                            let name = format!("check_{}", ln);
                            (Expr::Var(name.clone()), Some(St { line: ln, s: S::Assign(name, subj.clone()) }))
                        }
                    };
                    let mut arms = Vec::new();
                    let mut els: Option<Vec<St>> = None;
                    let mut picked: Option<(String, Vec<String>)> = None;
                    let mut only_picks = true;
                    loop {
                        match end {
                            End::Case(vals, tail, l) => {
                                if els.is_some() {
                                    return Err(dg(l, "`otherwise` must be the last part of a check.", "move the  otherwise  part to the end.").hl("otherwise").stop());
                                }
                                let (mut body, e2) = self.block()?;
                                if let Some(s) = tail {
                                    body.insert(0, St { line: l, s });
                                }
                                match vals {
                                    Some(vals) => {
                                        for v in &vals {
                                            match v {
                                                Expr::Call(n, a) if n == "case_pick__" => {
                                                    let (Expr::Str(set), Expr::Str(x)) = (&a[0], &a[1]) else { continue };
                                                    let p = picked.get_or_insert_with(|| (set.clone(), Vec::new()));
                                                    only_picks &= p.0 == *set;
                                                    p.1.push(x.clone());
                                                }
                                                _ => only_picks = false,
                                            }
                                        }
                                        let cond = vals.into_iter().map(|v| {
                                            let k = || b(key.clone());
                                            match v {
                                                Expr::Call(n, mut a) if n == "case_range__" => {
                                                    let z = a.pop().unwrap();
                                                    Expr::Bin("and", b(Expr::Bin(">=", k(), b(a.pop().unwrap()))), b(Expr::Bin("<=", k(), b(z))))
                                                }
                                                Expr::Call(n, mut a) if n == "case_cmp__" => {
                                                    let v = a.pop().unwrap();
                                                    let op = match &a[0] { Expr::Str(s) => ["<=", ">=", "!=", "<", ">"].into_iter().find(|o| o == s).unwrap(), _ => "==" };
                                                    Expr::Bin(op, k(), b(v))
                                                }
                                                Expr::Call(n, mut a) if n == "case_pick__" => Expr::Bin("==", k(), b(a.pop().unwrap())),
                                                v => Expr::Bin("==", k(), b(v)),
                                            }
                                        }).reduce(|a, c| Expr::Bin("or", b(a), b(c))).unwrap();
                                        arms.push((l, cond, body));
                                    }
                                    None => els = Some(body),
                                }
                                end = e2;
                            }
                            End::End(None, _) => break,
                            End::End(Some(w), _) if w == "check" => break,
                            End::End(Some(w), l) => return Err(wrong_end(&w, "check", l, ln)),
                            End::Else(_, l) => return Err(stray_else(l)),
                            End::Fails(_) => return Err(stray_part(&end)),
                            End::Eof => return Err(never_ends("check", ln)),
                        }
                    }
                    self.depth -= 1;
                    if arms.is_empty() {
                        return Err(dg(ln, "This `check` has no `is` lines.", "add one, like:  is 1, print(\"monday\")").hl("check").stop());
                    }
                    // every choice has to be dealt with, so a new one can't be forgotten
                    if let (Some((set, seen)), true, None) = (&picked, only_picks, &els) {
                        let left: Vec<String> = sugar::choice_list(set).unwrap_or_default().into_iter().filter(|x| !seen.contains(x)).collect();
                        if !left.is_empty() {
                            return Err(dg(ln, format!("This `check` forgets: {}.", left.join(", ")), format!("add  is {}.{}  or an  otherwise", set, left[0])).hl("check"));
                        }
                    }
                    if let Some(k) = keep {
                        out.push(k);
                    }
                    out.push(St { line: ln, s: S::If(arms, els) });
                }
                Some("try") => {
                    if t.len() > 1 {
                        return Err(dg(ln, "Put `try` on its own line.", "then the lines to try underneath, then  if it fails,  then  end try").hl("try").stop());
                    }
                    self.depth += 1;
                    let (body, end) = self.block()?;
                    let fail = match end {
                        End::Fails(_) => {
                            let (fb, e2) = self.block()?;
                            match e2 {
                                End::End(None, _) => {}
                                End::End(Some(w), _) if w == "try" => {}
                                End::End(Some(w), l) => return Err(wrong_end(&w, "try", l, ln)),
                                End::Else(_, l) => return Err(stray_else(l)),
                                End::Fails(l) => return Err(dg(l, format!("The `try` on line {} already has an `if it fails`.", ln), "delete this line.").hl("if").stop()),
                                End::Case(..) => return Err(stray_part(&e2)),
                                End::Eof => return Err(never_ends("try", ln)),
                            }
                            fb
                        }
                        End::End(None, _) => Vec::new(),
                        End::End(Some(w), _) if w == "try" => Vec::new(),
                        End::End(Some(w), l) => return Err(wrong_end(&w, "try", l, ln)),
                        End::Else(_, l) => return Err(stray_else(l)),
                        End::Case(..) => return Err(stray_part(&end)),
                        End::Eof => return Err(never_ends("try", ln)),
                    };
                    self.depth -= 1;
                    out.push(St { line: ln, s: S::Try(body, fail) });
                }
                Some("thing") => {
                    if self.depth > 0 {
                        return Err(dg(ln, "Things must be made on their own, not inside loops, ifs or functions.", "move this line to the top of your file.").hl("thing").stop());
                    }
                }
                Some("if") => {
                    if t.len() == 1 {
                        return Err(dg(ln, "`if` needs a check after it.", "like: if age < 12").hl("if").instead("if age < 12".into()));
                    }
                    let rest = &t[1..];
                    let (cond, used) = {
                        let mut ep = EP { t: rest, p: 0, ln, funcs: &self.funcs, imports: &self.imports, juxt: 0, split: false, percent: 0, known: &self.known, line: false };
                        (ep.expr()?, ep.p)
                    };
                    if used < rest.len() {
                        if !rest[used].is(",") {
                            let s = rest[used].show();
                            return Err(dg(ln, format!("I don't understand `{}` here.", s), "for a one-line if, put a comma before what to do, like: if age < 12, print(\"kid\")").hl(&s));
                        }
                        let after = &rest[used + 1..];
                        if after.is_empty() {
                            return Err(dg(ln, "There's nothing after the comma.", "write what to do, like: if age < 12, print(\"kid\")").hl(","));
                        }
                        let s = self.simple(after, ln)?;
                        out.push(St { line: ln, s: S::If(vec![(ln, cond, vec![St { line: ln, s }])], None) });
                        continue;
                    }
                    self.depth += 1;
                    let mut arms = Vec::new();
                    let mut els = None;
                    let mut c = (ln, cond);
                    loop {
                        let (body, end) = self.block()?;
                        match end {
                            End::Else(Some(nc), l) => {
                                arms.push((c.0, c.1, body));
                                c = (l, nc);
                            }
                            End::Else(None, _) => {
                                arms.push((c.0, c.1, body));
                                let (eb, end2) = self.block()?;
                                els = Some(eb);
                                match end2 {
                                    End::End(None, _) => {}
                                    End::End(Some(w), _) if w == "if" => {}
                                    End::End(Some(w), l) => return Err(wrong_end(&w, "if", l, ln)),
                                    End::Else(_, l) => {
                                        return Err(dg(l, format!("The `if` on line {} already has an `else`.", ln), "use  else if  for more checks, or delete this else.").hl("else").stop())
                                    }
                                    e @ (End::Case(..) | End::Fails(_)) => return Err(stray_part(&e)),
                                    End::Eof => return Err(never_ends("if", ln)),
                                }
                                break;
                            }
                            End::End(None, _) => {
                                arms.push((c.0, c.1, body));
                                break;
                            }
                            End::End(Some(w), l) => {
                                if w != "if" {
                                    return Err(wrong_end(&w, "if", l, ln));
                                }
                                arms.push((c.0, c.1, body));
                                break;
                            }
                            e @ (End::Case(..) | End::Fails(_)) => return Err(stray_part(&e)),
                            End::Eof => return Err(never_ends("if", ln)),
                        }
                    }
                    self.depth -= 1;
                    out.push(St { line: ln, s: S::If(arms, els) });
                }
                Some("loop") => {
                    // loop 10 down: count goes 9, 8, 7 ... 0
                    let mut t = t;
                    let from = t.get(2).and_then(|x| x.id()) == Some("from");
                    // loop 5 times
                    if let Some(k) = (2..t.len()).find(|k| t[*k].id() == Some("times") && t.get(*k + 1).map_or(true, |x| x.is(","))).filter(|k| !from && (matches!(t[*k - 1], Tok::Num(_)) || !self.known.contains("times"))) {
                        t.remove(k);
                    }
                    let down = !from && !self.known.contains("down") && t.len() > 2 && t[1].id() != Some("while") && t[1].id() != Some("until");
                    let mut d = 0i32;
                    let down = (1..t.len()).filter(|_| down).find(|k| {
                        d += (t[*k].is("(") || t[*k].is("[") || t[*k].is("[i")) as i32 - (t[*k].is(")") || t[*k].is("]")) as i32;
                        d == 0 && *k > 1 && t[*k].id() == Some("down") && t.get(*k + 1).map_or(true, |x| x.is(","))
                    });
                    if let Some(k) = down {
                        t.remove(k);
                    }
                    // loop 5, print("hi")   (a comma can also be part of what's being looped over)
                    let (mut head, mut line) = (self.loop_head(&t, ln), None);
                    if head.is_err() {
                        let mut depth = 0i32;
                        for k in 1..t.len() {
                            depth += (t[k].is("(") || t[k].is("[") || t[k].is("[i")) as i32 - (t[k].is(")") || t[k].is("]")) as i32;
                            if depth != 0 || !t[k].is(",") || k + 1 == t.len() {
                                continue;
                            }
                            if let Ok(h) = self.loop_head(&t[..k], ln) {
                                head = Ok(h);
                                self.loops += 1;
                                let s = self.simple(&t[k + 1..], ln);
                                self.loops -= 1;
                                line = Some(St { line: ln, s: s? });
                                break;
                            }
                        }
                    }
                    let (cnt, first) = head?;
                    let (body, end) = if let Some(s) = line {
                        (vec![s], End::End(None, ln))
                    } else {
                        self.depth += 1;
                        self.loops += 1;
                        let b = self.block()?;
                        self.loops -= 1;
                        self.depth -= 1;
                        b
                    };
                    match end {
                        End::End(None, _) => {}
                        End::End(Some(w), _) if w == "loop" => {}
                        End::End(Some(w), l) => return Err(wrong_end(&w, "loop", l, ln)),
                        End::Else(_, l) => return Err(stray_else(l)),
                        e @ (End::Case(..) | End::Fails(_)) => return Err(stray_part(&e)),
                        End::Eof => return Err(never_ends("loop", ln)),
                    }
                    // always / shrinks stay at the top of the loop
                    let at = body.iter().take_while(|s| matches!(s.s, S::Always(_) | S::Shrinks(_))).count();
                    let (mut body, mut cnt) = (body, cnt);
                    if let (Some(_), Some(n)) = (down, cnt.take_if(|_| down.is_some())) {
                        let top = format!("down_{}", ln);
                        out.push(St { line: ln, s: S::Assign(top.clone(), n) });
                        let v = || Expr::Var(top.clone());
                        sugar::swap_count(&mut body, &Expr::Bin("-", b(Expr::Bin("-", b(v()), b(Expr::Num(1.0)))), b(Expr::Var("count".into()))));
                        cnt = Some(v());
                    }
                    if let Some(f) = first {
                        body.insert(at, St { line: ln, s: f });
                    }
                    out.push(St { line: ln, s: S::Loop(cnt, body) });
                }
                // every 2 seconds ... end every     (or: every 2 seconds, spawn())
                Some("every") if every_line(&t).is_some() => {
                    let (e, tail) = every_line(&t).unwrap();
                    let gap = self.expr_all(&t[1..e], ln)?;
                    let timer = format!("every__{}", ln);
                    let now = || Expr::Call(format!("seconds{}b", MARK), vec![]);
                    let on_page = std::mem::replace(&mut self.in_page, false);
                    if !on_page {
                        self.timers.push(St { line: ln, s: S::Assign(timer.clone(), now()) });
                    }
                    let mut body = if on_page { vec![] } else { vec![St { line: ln, s: S::Assign(timer.clone(), now()) }] };
                    if let Some(k) = tail {
                        if k >= t.len() {
                            return Err(dg(ln, "There's nothing after the comma.", "write what to do, like: every 2 seconds, score += 1").hl(","));
                        }
                        body.push(St { line: ln, s: self.simple(&t[k..], ln)? });
                    } else {
                        self.depth += 1;
                        let (more, end) = self.block()?;
                        self.depth -= 1;
                        match end {
                            End::End(None, _) => {}
                            End::End(Some(w), _) if w == "every" => {}
                            End::End(Some(w), l) => return Err(wrong_end(&w, "every", l, ln)),
                            End::Else(_, l) => return Err(stray_else(l)),
                            e @ (End::Case(..) | End::Fails(_)) => return Err(stray_part(&e)),
                            End::Eof => return Err(never_ends("every", ln)),
                        }
                        body.extend(more);
                    }
                    self.in_page = on_page;
                    // on a page it's a clock of its own, that goes on while the page is open
                    if on_page {
                        if let Some((l, j)) = bad_jump(&body, false) {
                            return Err(dg(l, format!("`{}` can't jump out of an `every`.", j), "use an `if` inside it instead.").hl(j));
                        }
                        out.push(St { line: ln, s: S::Ui(Ui { kind: "every", args: vec![gap], look: vec![], bind: None, place: None }, body) });
                        continue;
                    }
                    let due = Expr::Bin(">=", b(Expr::Bin("-", b(now()), b(Expr::Var(timer)))), b(gap));
                    out.push(St { line: ln, s: S::If(vec![(ln, due, body)], None) });
                }
                // swap a, b   (or two places in lists)
                Some("swap") if t.len() > 3 && !self.funcs.contains_key("swap") && !self.known.contains("swap") => {
                    let mut depth = 0i32;
                    let mid = t.iter().position(|x| {
                        depth += (x.is("(") || x.is("[") || x.is("[i")) as i32 - (x.is(")") || x.is("]")) as i32;
                        depth == 0 && (x.is(",") || x.id() == Some("and"))
                    });
                    let how = || dg(ln, "Write the two things to swap, with a comma between them.", "like: swap first, second").hl("swap");
                    let Some(m) = mid else { return Err(how()) };
                    let (x, y) = (self.expr_all(&t[1..m], ln)?, self.expr_all(&t[m + 1..], ln)?);
                    let keep = format!("swap__{}", ln);
                    let put = |to: &Expr, v: Expr| match to {
                        Expr::Var(n) => Some(S::Assign(n.clone(), v)),
                        Expr::Index(l, i) => match &**l {
                            Expr::Var(n) => Some(S::SetItem(n.clone(), (**i).clone(), v)),
                            _ => None,
                        },
                        Expr::Dot(o, f, None) => match &**o {
                            Expr::Var(n) => Some(S::SetField(n.clone(), f.clone(), v)),
                            _ => None,
                        },
                        _ => None,
                    };
                    let (Some(one), Some(two)) = (put(&x, y.clone()), put(&y, Expr::Var(keep.clone()))) else { return Err(how()) };
                    out.push(St { line: ln, s: S::Assign(keep, x) });
                    out.push(St { line: ln, s: one });
                    out.push(St { line: ln, s: two });
                }
                Some("function") => {
                    if self.depth > 0 {
                        // the block above was never closed. (When it's further to the right, `better` says what's really wrong)
                        self.i -= 1;
                        return Ok((out, End::Eof));
                    }
                    let method = t[2].is(".");
                    let name = if method { format!("{}.{}", t[1].id().unwrap(), t[3].id().unwrap().to_lowercase()) } else { t[1].id().unwrap().to_string() };
                    let mut params = if method { vec!["me".to_string()] } else { Vec::new() };
                    let mut k = if method { 4 } else { 2 };
                    while !t[k].is("=") {
                        if let Some(p) = t[k].id() {
                            if !reserved(p) && !PAGE_WORDS.contains(&p) && !PAGE_BLOCKS.contains(&p) && builtin(p).is_none() && self.funcs.contains_key(p) {
                                return Err(dg(ln, format!("`{}` is already the name of a function or thing, so it can't be an input too.", p), format!("pick another name, like: my_{}", p)).hl(p).swap(&format!("my_{}", p)).stop());
                            }
                            params.push(p.to_string());
                        }
                        k += 1;
                    }
                    let rest = &t[k + 1..];
                    let saved = (self.loops, self.in_func);
                    self.loops = 0;
                    self.in_func = true;
                    let mut f = Func { name, params, locals: Vec::new(), body: Vec::new(), one: None, line: ln };
                    // function size x = if x > 9 then "big" else "small"
                    let picks = rest.first().map_or(false, |x| x.id() == Some("if")) && {
                        let mut deep = 0; // a comma inside brackets doesn't end the question
                        rest.iter().take_while(|x| { if x.is("(") || x.is("[") { deep += 1 } else if x.is(")") || x.is("]") { deep -= 1 } !(x.is(",") && deep == 0) }).any(|x| x.id() == Some("then"))
                    };
                    if picks {
                        f.one = Some(self.expr_all(rest, ln)?);
                    } else if !rest.is_empty() {
                        self.one_line = true;
                        let it = self.simple(rest, ln);
                        self.one_line = false;
                        match it? {
                            S::Do(e) => f.one = Some(e),
                            s => f.body.push(St { line: ln, s }),
                        }
                    } else {
                        self.depth += 1;
                        let (body, end) = self.block()?;
                        self.depth -= 1;
                        match end {
                            End::End(None, _) => {}
                            End::End(Some(w), _) if w == "function" => {}
                            End::End(Some(w), l) => return Err(wrong_end(&w, "function", l, ln)),
                            End::Else(_, l) => return Err(stray_else(l)),
                            e @ (End::Case(..) | End::Fails(_)) => return Err(stray_part(&e)),
                            End::Eof => return Err(never_ends("function", ln)),
                        }
                        f.body = body;
                        misplaced(&f.body, 0)?;
                    }
                    (self.loops, self.in_func) = saved;
                    self.defs.push(f);
                }
                _ => {
                    let s = self.simple(&t, ln)?;
                    out.push(St { line: ln, s });
                }
            }
        }
        Ok((out, End::Eof))
    }
}

// ----------------------------------------------------------------- checker + code generator

#[derive(Clone, Copy, PartialEq, Debug)]
enum E {
    Unknown,
    Num,
    Text,
    Bool,
    Thing(u8),
    No, // `nothing`, until a thing is put in too
    Of(u16), // a list or dictionary inside this one: its number in KINDS
}
thread_local! {
    static LIVE_ON: std::cell::Cell<bool> = std::cell::Cell::new(false); // the program shares something between pages
    static KINDS: std::cell::RefCell<Vec<Ty>> = std::cell::RefCell::new(Vec::new());
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Ty {
    Num,
    Text,
    Bool,
    Unit,
    No, // `nothing`: there's no thing here. It goes wherever a thing goes
    Py,
    List(E),
    Dict(E), // keys are always text
    Thing(u8),
}

fn elem(e: E) -> Ty {
    match e {
        E::Num => Ty::Num,
        E::Bool => Ty::Bool,
        E::Thing(i) => Ty::Thing(i),
        E::No => Ty::No,
        E::Of(i) => KINDS.with(|k| k.borrow()[i as usize]),
        _ => Ty::Text,
    }
}
fn to_elem(t: Ty) -> Option<E> {
    match t {
        Ty::Num => Some(E::Num),
        Ty::Text => Some(E::Text),
        Ty::Bool => Some(E::Bool),
        Ty::Thing(i) => Some(E::Thing(i)),
        Ty::No => Some(E::No),
        Ty::List(_) | Ty::Dict(_) => KINDS.with(|k| {
            let mut k = k.borrow_mut();
            let i = k.iter().position(|x| *x == t).unwrap_or_else(|| {
                k.push(t);
                k.len() - 1
            });
            Some(E::Of(i as u16))
        }),
        _ => None,
    }
}
fn merge_e(a: E, b: E) -> Option<E> {
    match (a, b) {
        _ if a == b => Some(a),
        (E::Unknown, x) | (x, E::Unknown) => Some(x),
        (E::No, E::Thing(_)) => Some(b),
        (E::Thing(_), E::No) => Some(a),
        (E::Of(_), E::Of(_)) => merge(elem(a), elem(b)).and_then(to_elem),
        _ => None,
    }
}
// two kinds that can live in the same variable (an empty list fits any list)
fn merge(a: Ty, b: Ty) -> Option<Ty> {
    match (a, b) {
        _ if a == b => Some(a),
        (Ty::No, x) if x != Ty::Unit => Some(x),
        (Ty::Thing(_), Ty::No) => Some(a),
        (Ty::List(x), Ty::List(y)) => merge_e(x, y).map(Ty::List),
        (Ty::Dict(x), Ty::Dict(y)) => merge_e(x, y).map(Ty::Dict),
        _ => None,
    }
}

fn tname(t: Ty) -> String {
    let of = |e: E| match e {
        E::Num => "numbers",
        E::Text => "text",
        E::Bool => "true/false",
        E::Thing(_) => "things",
        E::No => "nothing",
        E::Of(_) => if matches!(elem(e), Ty::List(_)) { "lists" } else { "dictionaries" },
        E::Unknown => "",
    };
    match t {
        Ty::Num => "a number".into(),
        Ty::Text => "text".into(),
        Ty::Bool => "true/false".into(),
        Ty::Unit | Ty::No => "nothing".into(),
        Ty::Py => "a Python thing".into(),
        Ty::Thing(_) => "a thing".into(),
        Ty::List(E::Unknown) => "a list".into(),
        Ty::List(e) => format!("a list of {}", of(e)),
        Ty::Dict(E::Unknown) => "a dictionary".into(),
        Ty::Dict(e) => format!("a dictionary of {}", of(e)),
    }
}
fn ety(e: E) -> String {
    match e {
        E::Num => "f64".into(),
        E::Bool => "bool".into(),
        E::Thing(i) => format!("Th<T{}>", i),
        E::No => "()".into(),
        E::Of(_) => rty(elem(e)),
        _ => "String".into(),
    }
}
fn rty(t: Ty) -> String {
    match t {
        Ty::Num => "f64".into(),
        Ty::Text => "String".into(),
        Ty::Bool => "bool".into(),
        Ty::Unit | Ty::No => "()".into(),
        Ty::Py => "Py".into(),
        Ty::Thing(i) => format!("Th<T{}>", i),
        Ty::List(e) => format!("Lst<{}>", ety(e)),
        Ty::Dict(e) => format!("Dct<{}>", ety(e)),
    }
}
fn rdefault(t: Ty) -> &'static str {
    match t {
        Ty::Num => "0.0",
        Ty::Text => "String::new()",
        Ty::Bool => "false",
        Ty::Unit => "()",
        Ty::Py => "Py(std::ptr::null_mut())",
        Ty::List(_) => "newlst(Vec::new())",
        Ty::Dict(_) => "newdct(Vec::new())",
        Ty::Thing(_) | Ty::No => "Th(None)",
    }
}
// Turns any name into a safe Rust identifier.
fn rid(n: &str) -> String {
    let mut s = String::new();
    for ch in n.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            s.push(ch);
        } else {
            s.push_str(&format!("_u{:x}", ch as u32));
        }
    }
    s
}

type V = Option<(Ty, String)>;

// how a place looks in a message: grid[..], hero.bag
fn place_name(e: &Expr) -> String {
    match e {
        Expr::Var(n) => n.clone(),
        Expr::Dot(o, f, _) => format!("{}.{}", place_name(o), f),
        Expr::Index(o, _) => format!("{}[..]", place_name(o)),
        _ => "this".into(),
    }
}
// something you can change: a name, a part of a thing, a spot in a list, or any mix of them
fn is_place(e: &Expr) -> bool {
    match e {
        Expr::Var(_) => true,
        Expr::Index(o, _) | Expr::Dot(o, _, None) => is_place(o),
        _ => false,
    }
}
fn set_place(p: Expr, v: Expr) -> S {
    match p {
        Expr::Var(n) => S::Assign(n, v),
        Expr::Index(o, i) if matches!(*o, Expr::Var(_)) => S::SetItem(place_name(&o), *i, v),
        Expr::Dot(o, f, None) if matches!(*o, Expr::Var(_)) => S::SetField(place_name(&o), f, v),
        p => S::Put(p, v),
    }
}

macro_rules! q {
    ($e:expr) => {
        match $e {
            Some(v) => v,
            None => return Ok(None),
        }
    };
}

// hands some text over to read, without copying it first. Not when working out the other inputs could change it
fn lent(code: &str, others: &[&str]) -> String {
    match code.strip_suffix(".clone()") {
        Some(c) if c.chars().all(|x| x.is_alphanumeric() || x == '_' || x == '.') && !others.iter().any(|o| o.contains("(g")) => format!("&{}", c),
        _ => format!("&{}", code),
    }
}
struct C {
    src: Vec<String>,
    vars: HashMap<String, Ty>,
    assigned: HashSet<String>,
    fp: HashMap<String, Vec<Option<Ty>>>,
    fr: HashMap<String, Option<Ty>>,
    said: HashSet<String>,             // functions that say what kinds they take
    faces: Vec<(usize, Vec<usize>)>,   // interfaces, and the things that can do them
    fnames: HashMap<String, Vec<String>>,
    changed: bool,
    fin: bool,
    params: Vec<(String, Option<Ty>)>,
    cur: Option<String>,
    counted: usize,
    items: Vec<(usize, E)>,
    over: Vec<Expr>,                          // what each of those loops goes through
    spans: Vec<usize>,                        // the older way to count: which loops have a number of their own (v1), not just the round (c1)
    tries: Vec<(usize, usize, [bool; 4])>,    // the `try` blocks around this line: number, how many loops are around it, and if a return (1), loopend (2) or skip (3) leaves it
    tried: usize,
    names: Vec<(String, usize, Option<E>)>,   // loop p in players: its name, which loop, what it holds (None = a number)
    live: Vec<String>,                        // variables shared by every open page
    guess: Vec<(usize, usize)>,               // parts that are lists of something, read from text
    saved: Vec<String>,                       // variables that are still there the next time
    looped: HashMap<String, Ty>,              // loop p in players: what p was, for the editor
    sums: HashSet<String>,                    // what the program counts with += or -=, so two people's changes both count
    rounds: Vec<Vec<String>>, // what the loops around this line set anew every round
    uses_win: bool,
    saw_show: bool,
    ldepth: usize,
    draw_marks: Vec<String>, // what a drawing call looks like, incl. user functions that draw
    ln: usize,
    js: bool,              // making a browser page (JavaScript) instead of an exe
    py_mods: Vec<String>, // Python libraries the browser page has to load first
    things: Vec<(String, Vec<String>)>, // thing name, its parts
    tf: Vec<Vec<Option<Ty>>>,          // what kind of value each part holds
    debug: bool,
    watch: bool,
    if_line: usize, // the `if` whose lines come next, so  if x > 3, print(x)  is one step
    tasks: bool, // the program uses `start`
    impure: HashMap<String, String>, // functions that can't run on many cores at once, and why
    acts: HashSet<String>,           // functions that do something, apart from giving back an answer
    tests: Vec<(String, String, usize)>, // test blocks: function name, title, line
    contracts: HashSet<String>, // functions that make promises
    helpers: HashSet<String>,   // one-line functions they use
    trust: bool,                // inside proven code: calls don't need checking again
    guard: Option<String>,      // proven code: stop if a whole number gets too big to be exact
    in_promise: bool,
    in_spec: bool,
}

impl C {
    fn e<T>(&self, msg: impl Into<String>, fix: impl Into<String>) -> R<T> {
        Err(dg(self.ln, msg, fix))
    }
    fn unit_err<T>(&self) -> R<T> {
        self.e("Part of this line doesn't give back a value.", "only functions that use  return  (or one-line maths functions) give back a value.")
    }
    fn num(&self, v: (Ty, String)) -> R<String> {
        match v.0 {
            Ty::Num => Ok(v.1),
            // circle "a" 20 5 red
            Ty::Text if self.fin && self.tries.is_empty() && !self.src.get(self.ln.wrapping_sub(1)).map_or(true, |l| l.to_lowercase().contains("number")) && plain_text(&v.1).map_or(false, |s| s.trim().parse::<f64>().is_err()) => {
                let s = plain_text(&v.1).unwrap();
                Err(dg(self.ln, format!("A number is needed here, but \"{}\" is text.", s), "write a number, or check that everything on this line is in the right place.").hl(&s))
            }
            Ty::Text => Ok(format!("tonum({}{}, {})", self.r(), v.1, self.ln)),
            Ty::Py => Ok(format!("py_f({}{}, {})", self.r(), v.1, self.ln)),
            Ty::Bool => self.e("true/false can't be used as a number.", "use a number here instead."),
            Ty::List(_) => self.e("A list can't be used as a number.", "to get one thing out of it, write its number after it, like: names 1   (or length(names) for how many)"),
            Ty::Dict(_) => self.e("A dictionary can't be used as a number.", "to get one thing out of it, write its key after it, like: ages \"Sam\""),
            t if self.is_row(t) => self.e("This list mixes numbers and text, so it can't be used as a whole here.", "use one place in it, like: row[2]   or give the places names: name, price = row"),
            Ty::Thing(_) => self.e("A thing can't be used as a number.", "use one of its parts, like: p.health"),
            Ty::No => Err(self.no_way(Ty::Num)),
            Ty::Unit => self.unit_err(),
        }
    }
    fn txt(&self, v: (Ty, String)) -> R<String> {
        match v.0 {
            Ty::Num => Ok(format!("numtxt({})", v.1)),
            Ty::Text => Ok(v.1),
            Ty::Bool => Ok(format!("booltxt({})", v.1)),
            Ty::Py => Ok(format!("py_s({}{})", self.r(), v.1)),
            Ty::List(E::Unknown) if !self.js && v.1.starts_with("newlst(") => Ok("String::from(\"[]\")".into()),
            Ty::List(_) => Ok(format!("ltxt({}{})", self.r(), v.1)),
            Ty::Dict(_) => Ok(format!("dtxt({}{})", self.r(), v.1)),
            Ty::Thing(_) => Ok(if self.js { format!("show1({})", v.1) } else { format!("({}).show()", v.1) }),
            Ty::No => Ok(if self.js { "\"nothing\"".into() } else { "String::from(\"nothing\")".into() }),
            Ty::Unit => self.unit_err(),
        }
    }
    fn topy(&self, v: (Ty, String)) -> R<String> {
        match v.0 {
            Ty::Num => Ok(format!("py_num({})", v.1)),
            Ty::Text => Ok(format!("py_txt({}{})", self.r(), v.1)),
            Ty::Bool => Ok(format!("py_bool({})", v.1)),
            Ty::Py => Ok(v.1),
            Ty::List(E::Of(_)) | Ty::Dict(E::Of(_)) => self.e("Lists inside lists can't be given to Python yet.", "give Python one simple list at a time."),
            Ty::List(E::Thing(_)) | Ty::Dict(E::Thing(_)) | Ty::Thing(_) => self.e("Things can't be given to Python.", "give Python their parts instead, like: p.health"),
            Ty::List(_) => Ok(format!("py_lst({}{})", self.r(), v.1)),
            Ty::Dict(_) => Ok(if self.js { format!("py_lst({})", v.1) } else { format!("py_dict(&{})", v.1) }),
            Ty::No => Ok(if self.js { "null".into() } else { "py_none()".into() }),
            Ty::Unit => self.unit_err(),
        }
    }
    fn cond(&self, v: (Ty, String), what: &str) -> R<String> {
        match v.0 {
            Ty::Bool => Ok(v.1),
            Ty::Py => Ok(format!("py_truth({}{}, {})", self.r(), v.1, self.ln)),
            Ty::Thing(_) => self.e(format!("`{}` needs a check, but this is a thing.", what), format!("to see if there is one, write it like: {} p is not nothing", what)),
            _ => self.e(format!("`{}` needs a check, like  age < 12, but this is {}.", what, tname(v.0)), format!("like: {} age < 12", what)),
        }
    }
    fn rd(&self, code: String, t: Ty) -> String {
        if !self.js && matches!(t, Ty::Text | Ty::Py | Ty::List(_) | Ty::Dict(_) | Ty::Thing(_)) { format!("{}.clone()", code) } else { code }
    }
    // `&` in Rust, nothing in JavaScript
    fn r(&self) -> &'static str {
        if self.js { "" } else { "&" }
    }
    // `nothing` where a number, text or a list goes. They always hold something
    fn no_way(&self, t: Ty) -> Diag {
        let (fix, now) = match t {
            Ty::Text => ("for text, use the empty text \"\" in its place, here and where you check it.", "\"\""),
            Ty::List(_) => ("for a list, use the empty list [] in its place, here and where you check it.", "[]"),
            Ty::Bool => ("for true/false, use `false` in its place.", "false"),
            Ty::Num => ("for a number, use one that it can never be, like -1, here and where you check it.", ""),
            _ => ("use an empty one in its place.", ""),
        };
        let d = dg(self.ln, format!("`nothing` only goes where a thing goes, and this is {}.", tname(t)), fix).hl("nothing");
        if now.is_empty() { d } else { d.swap(now) }
    }
    // a value going into a slot that already holds `want`
    // the kinds the program says:  price as number     and what an interface asks for
    fn say_kinds(&mut self, defs: &[Func]) -> R<()> {
        let k = kinds::KINDS.with(|k| std::mem::take(&mut *k.borrow_mut()));
        if k.functions.is_empty() && k.parts.is_empty() && k.vars.is_empty() && k.faces.is_empty() {
            return Ok(());
        }
        // the thing itself, then what it's built on
        let line_of = |n: &str| { let mut all = vec![n.to_string()]; while let Some(p) = k.parent.get(all.last().unwrap()).filter(|p| !all.contains(p)) { all.push(p.clone()); } all };
        for (i, (tn, parts)) in self.things.clone().iter().enumerate() {
            for t in line_of(tn) {
                let Some(said) = k.parts.get(plain(&t)) else { continue };
                for (n, kind) in &said.inputs {
                    if let Some(p) = parts.iter().position(|p| plain(p) == plain(n)) {
                        self.said.insert(format!("thing {}", plain(tn)));
                        self.tf[i][p] = Some(self.kind_ty(kind, said.line)?);
                    }
                }
            }
        }
        for f in defs {
            let (thing, act) = f.name.split_once('.').map_or(("", f.name.as_str()), |x| x);
            let names = if thing.is_empty() { vec![f.name.clone()] } else { line_of(thing).iter().map(|t| format!("{}.{}", t, act)).collect() };
            let Some(said) = names.iter().find_map(|n| k.functions.get(n).or_else(|| k.functions.get(&no_marks(n)))) else { continue };
            for (n, kind) in &said.inputs {
                if let Some(p) = f.params.iter().position(|p| plain(p) == plain(n)) {
                    self.fp.get_mut(&f.name).unwrap()[p] = Some(self.kind_ty(kind, said.line)?);
                }
            }
            if let Some(g) = &said.gives {
                let t = self.kind_ty(g, said.line)?;
                if self.fr[&f.name] == Some(Ty::Unit) {
                    return Err(dg(said.line, format!("`{}` says it gives {}, but it never gives anything back.", act, g.say()), "add a line like:  return 0").hl("gives"));
                }
                self.fr.insert(f.name.clone(), Some(t));
            }
            self.said.insert(f.name.clone());
        }
        for (ln, n, kind) in &k.vars {
            let t = self.kind_ty(kind, *ln)?;
            let home = defs.iter().find(|f| *ln > f.line && *ln <= max_line(&f.body) && f.locals.iter().any(|l| plain(l) == n));
            match home {
                Some(f) => {
                    let p = f.params.len() + f.locals.iter().position(|l| plain(l) == n).unwrap();
                    self.fp.get_mut(&f.name).unwrap()[p] = Some(t);
                }
                None => {
                    let name = self.assigned.iter().find(|a| plain(a) == n).cloned().unwrap_or(n.clone());
                    self.vars.insert(name, t);
                }
            }
        }
        for (name, f) in &k.faces {
            let me = self.things.iter().position(|t| t.0 == *name);
            for b in &f.by {
                let Some(i) = self.things.iter().position(|t| t.0 == *b) else { continue };
                if let Some(me) = me {
                    let p = self.things[me].1.iter().position(|p| *p == format!("as_{}", b)).unwrap();
                    self.tf[me][p] = Some(Ty::Thing(i as _));
                }
                let bad = |what: String, how: String| Err(dg(f.at.iter().find(|a| a.0 == *b).map_or(f.line, |a| a.1), format!("`{}` says it's `{}`, but {}", b, name, what), how).hl(name));
                for (p, kind) in &f.parts {
                    let want = self.kind_ty(kind, f.line)?;
                    let Some(at) = self.things[i].1.iter().position(|x| plain(x) == p) else {
                        if self.fnames.contains_key(&format!("{}.{}", b, p)) { continue }
                        return bad(format!("it has no part called `{}`.", p), format!("add it to its line:  thing {} is {} has {} as {}", b, name, p, kind.say()));
                    };
                    match self.tf[i][at] {
                        Some(t) if t != want => return bad(format!("its `{}` is {} and not {}.", p, self.kind_name(t), self.kind_name(want)), format!("make it  {} as {}", p, kind.say())),
                        _ => self.tf[i][at] = Some(want),
                    }
                    if me.is_some() {
                        self.fr.insert(format!("{}.{}", name, p), Some(want));
                    }
                }
                for (a, inputs, gives) in &f.can {
                    let key = format!("{}.{}", b, a);
                    let names = inputs.iter().map(|i| i.0.clone()).collect::<Vec<_>>().join(", ");
                    let Some(ps) = self.fnames.get(&key).cloned() else {
                        return bad(format!("it can't `{}` yet.", a), format!("make it, like:  function {} {} =", key, names));
                    };
                    if ps.len() != inputs.len() + 1 {
                        return bad(format!("its `{}` takes {} input{} and not {}.", a, ps.len() - 1, if ps.len() == 2 { "" } else { "s" }, inputs.len()), format!("it should be:  function {} {} =", key, names));
                    }
                    for (n, (p, kind)) in inputs.iter().enumerate() {
                        let want = self.kind_ty(kind, f.line)?;
                        match self.fp[&key][n + 1] {
                            Some(t) if t != want => return bad(format!("its `{}` takes {} for `{}` and not {}.", a, self.kind_name(t), p, self.kind_name(want)), format!("make it  {} as {}", p, kind.say())),
                            _ => self.fp.get_mut(&key).unwrap()[n + 1] = Some(want),
                        }
                        if let Some(v) = self.fp.get_mut(&format!("{}.{}", name, a)) { v[n + 1] = Some(want); }
                    }
                    let want = match gives { Some(g) => Some(self.kind_ty(g, f.line)?), None => None };
                    match (want, self.fr[&key]) {
                        (Some(w), Some(t)) if t != w => return bad(if t == Ty::Unit { format!("its `{}` doesn't give anything back.", a) } else { format!("its `{}` gives {} and not {}.", a, self.kind_name(t), self.kind_name(w)) }, format!("it should give {}", gives.as_ref().unwrap().say())),
                        (Some(w), _) => {
                            self.fr.insert(key.clone(), Some(w));
                            self.said.insert(key);
                            if me.is_some() { self.fr.insert(format!("{}.{}", name, a), Some(w)); }
                        }
                        _ => {}
                    }
                }
                self.fp.get_mut(&format!("{}.text", b)).map(|v| v[0] = Some(Ty::Thing(i as _)));
            }
            if let Some(me) = me {
                self.faces.push((me, f.by.iter().filter_map(|b| self.things.iter().position(|t| t.0 == *b)).collect()));
                for (n, ps) in self.fp.iter_mut().filter(|x| x.0.starts_with(&format!("{}.", name))) {
                    ps[0] = Some(Ty::Thing(me as _));
                    if n.ends_with(".text") { self.fr.insert(n.clone(), Some(Ty::Text)); }
                }
            }
        }
        Ok(())
    }
    fn kind_ty(&self, k: &kinds::Kind, ln: usize) -> R<Ty> {
        use kinds::Kind;
        Ok(match k {
            Kind::Num => Ty::Num,
            Kind::Text => Ty::Text,
            Kind::Bool => Ty::Bool,
            Kind::List(k) => Ty::List(to_elem(self.kind_ty(k, ln)?).unwrap()),
            Kind::Dict(k) => Ty::Dict(to_elem(self.kind_ty(k, ln)?).unwrap()),
            Kind::Thing(n) => match self.things.iter().position(|t| plain(&t.0) == n) {
                Some(i) => Ty::Thing(i as _),
                // choices status has new, paid      then   state as status
                None if sugar::choice_list(n).is_some() => Ty::Text,
                None => {
                    let all: Vec<&str> = self.things.iter().map(|t| t.0.as_str()).chain(["number", "text", "list", "dictionary"]).collect();
                    let d = dg(ln, format!("There's no kind of value called `{}`.", n), "kinds are: number, text, yes/no, list of number, dictionary of text, or the name of a thing").hl(n);
                    return Err(match suggest(n, all.into_iter()) { Some(s) => d.swap(&s), None => d });
                }
            },
        })
    }
    // like tname, with the thing's own name
    fn kind_name(&self, t: Ty) -> String {
        let many = |e: E| match elem(e) { Ty::Num => "numbers".to_string(), Ty::Bool => "yes/no".into(), t => self.kind_name(t).trim_start_matches("an ").trim_start_matches("a ").to_string() };
        match t {
            Ty::Thing(i) if !self.is_row(t) && !self.is_rec(t) => { let n = plain(&self.things[i as usize].0); format!("{} {}", if n.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" }, n) }
            Ty::List(e) if e != E::Unknown => format!("a list of {}", many(e)),
            Ty::Dict(e) if e != E::Unknown => format!("a dictionary of {}", many(e)),
            t => tname(t),
        }
    }
    // an invoice where something payable is wanted
    fn as_face(&self, want: Ty, v: (Ty, String)) -> (Ty, String) {
        // [invoice(5), invoice(7)]  written right here can become a list of payable things. A list that lives somewhere else can't:
        // adding to the copy wouldn't change the first one
        if let (Ty::List(we), Ty::List(ve)) = (want, v.0) {
            let fresh = v.1.starts_with(if self.js { "[" } else { "newlst(vec![" });
            if we == ve || !fresh || !matches!((elem(we), elem(ve)), (Ty::Thing(_), Ty::Thing(_))) {
                return v;
            }
            let one = self.as_face(elem(we), (elem(ve), if self.js { "x".into() } else { "x.clone()".into() }));
            return if one.0 != elem(we) { v } else { (want, if self.js { format!("{}.map(x => {})", v.1, one.1) } else { format!("{{ let l = {}; let l = l.borrow().iter().map(|x| {}).collect(); newlst(l) }}", v.1, one.1) }) };
        }
        let (Ty::Thing(w), Ty::Thing(i)) = (want, v.0) else { return v };
        let Some((_, by)) = self.faces.iter().find(|f| f.0 == w as usize && f.1.contains(&(i as usize))) else { return v };
        let parts: Vec<String> = by.iter().zip(&self.things[w as usize].1).map(|(b, p)| format!("f_{}: {}", rid(p), if *b == i as usize { v.1.clone() } else if self.js { "null".into() } else { "Th(None)".into() })).collect();
        (want, if self.js { format!("({{ $t: {:?}, {} }})", self.things[w as usize].0, parts.join(", ")) } else { format!("mkth(T{} {{ {} }})", w, parts.join(", ")) })
    }
    fn fit(&self, want: Ty, v: (Ty, String), name: &str) -> R<String> {
        let v = self.as_face(want, v);
        if v.0 == want {
            return Ok(v.1);
        }
        if v.0 == Ty::No && want != Ty::Py {
            return Err(self.no_way(want));
        }
        match (want, v.0) {
            (Ty::Py, _) => self.topy(v),
            // an empty list fits where a list of anything goes
            (Ty::List(_), Ty::List(E::Unknown)) | (Ty::Dict(_), Ty::Dict(E::Unknown)) => Ok(v.1),
            (Ty::Num, Ty::Py) => self.num(v),
            (Ty::Text, Ty::Py) => self.txt(v),
            (Ty::Bool, Ty::Py) => Ok(format!("py_truth({}{}, {})", self.r(), v.1, self.ln)),
            _ => {
                let fix = match (want, v.0) {
                    (Ty::Num, Ty::Text) => format!("to turn the text into a number, write:  {} = number(...)", name),
                    (Ty::Text, Ty::Num) => format!("to turn the number into text, write:  {} = text(...)", name),
                    _ => format!("use a new name for this value, like:  {}2 = ...", name),
                };
                self.e(format!("`{}` holds {}, but this line tries to put {} in it. A variable keeps the same kind of value.", name, self.kind_name(want), self.kind_name(v.0)), fix)
                    .map_err(|d: Diag| d.hl(name))
            }
        }
    }

    fn ex(&mut self, e: &Expr) -> R<V> {
        // something that only had `nothing` in it so far may get a thing later on
        Ok(self.ex_any(e)?.filter(|v| self.fin || v.0 != Ty::No || v.1 == "null" || v.1 == "Th(None)"))
    }
    fn ex_any(&mut self, e: &Expr) -> R<V> {
        Ok(match e {
            Expr::Num(v) => Some((Ty::Num, if self.js { format!("{:?}", v) } else { format!("{:?}_f64", v) })),
            Expr::Str(s) => Some((Ty::Text, if self.js { format!("{:?}", s) } else { format!("String::from({:?})", s) })),
            Expr::Bool(x) => Some((Ty::Bool, x.to_string())),
            Expr::Var(n) if n == "result" && self.in_promise => {
                let f = self.cur.clone().unwrap();
                match self.fr[&f] {
                    Some(Ty::Unit) => return Err(dg(self.ln, "This function doesn't give back anything, so there's no `result`.", "add a  return  line, or promise something about what it changes.").hl("result")),
                    t => t.map(|t| (t, "result".to_string())),
                }
            }
            Expr::Quant(all, over, check) => {
                if let Some(n) = ["count", "item"].iter().find(|n| self.assigned.contains(**n) || self.params.iter().any(|p| p.0 == **n)) {
                    return Err(dg(self.ln, format!("`{}` is one of your own variables here, so `every` and `some` can't use it.", n), format!("rename your variable, like: my_{}", n)).hl(if *all { "every" } else { "some" }));
                }
                let word = if *all { "every" } else { "some" };
                let (t, oc) = q!(self.ex(over)?);
                let (t, oc) = if let Ty::Dict(_) = t { (Ty::List(E::Text), format!("dkeys({}{})", self.r(), oc)) } else { (t, oc) };
                if t == Ty::List(E::Unknown) {
                    return Ok(if self.fin { Some((Ty::Bool, all.to_string())) } else { None });
                }
                self.counted += 1;
                let k = self.counted;
                if let Ty::List(e) = t {
                    self.items.push((k, e));
                    self.over.push((**over).clone());
                }
                let cv = self.ex(check);
                if let Ty::List(_) = t {
                    self.items.pop();
                    self.over.pop();
                }
                self.counted -= 1;
                let cv = q!(cv?);
                let cc = self.cond(cv, word)?;
                let hit = if *all { format!("!({})", cc) } else { format!("({})", cc) };
                let code = match (t, self.js) {
                    (Ty::List(_), true) => format!("(await (async () => {{ const l{k} = {oc}; for (let i{k} = 0; i{k} < l{k}.length; i{k}++) {{ const it{k} = l{k}[i{k}], c{k} = i{k}; if ({hit}) return {}; }} return {all}; }})())", !all),
                    (Ty::List(_), false) => format!("{{ let l{k} = {oc}; let mut ok{k} = {all}; let mut i{k} = 0usize; loop {{ let it{k} = match l{k}.borrow().get(i{k}) {{ Some(x) => x.clone(), None => break }}; let c{k} = i{k} as f64; i{k} += 1; if {hit} {{ ok{k} = {}; break; }} }} ok{k} }}", !all),
                    (_, js) => {
                        let n = self.num((t, oc))?;
                        if js {
                            format!("(await (async () => {{ const n{k} = Math.trunc({n}); for (let c{k} = 0; c{k} < n{k}; c{k}++) {{ if ({hit}) return {}; }} return {all}; }})())", !all)
                        } else {
                            format!("{{ let mut ok{k} = {all}; for i{k} in 0..upto({n}) {{ let c{k} = i{k} as f64; if {hit} {{ ok{k} = {}; break; }} }} ok{k} }}", !all)
                        }
                    }
                };
                Some((Ty::Bool, code))
            }
            Expr::Each(pick, over, body) => {
                let word = if *pick { "only" } else { "each" };
                if let Some(n) = ["count", "item"].iter().find(|n| self.assigned.contains(**n) || self.params.iter().any(|p| p.0 == **n)) {
                    return Err(dg(self.ln, format!("`{}` is one of your own variables here, so `{}` can't use it.", n, word), format!("rename your variable, like: my_{}", n)).hl(word));
                }
                let (t, oc) = q!(self.ex(over)?);
                let (t, oc) = if let Ty::Dict(_) = t { (Ty::List(E::Text), format!("dkeys({}{})", self.r(), oc)) } else { (t, oc) };
                if t == Ty::List(E::Unknown) {
                    // nothing is in it yet, so nothing comes out
                    return Ok(if self.fin { Some((t, "newlst(Vec::new())".into())).map(|v| if self.js { (t, "[]".to_string()) } else { v }) } else { None });
                }
                // the letters of a text
                let (t, oc) = if t == Ty::Text && (*pick || uses_item(body)) { (Ty::List(E::Text), format!("tsplit({r}{}, {r}{})", oc, if self.js { "\"\"" } else { "String::new()" }, r = self.r())) } else { (t, oc) };
                if *pick && !matches!(t, Ty::List(_)) {
                    return Err(dg(self.ln, format!("`only` picks things out of a list, but this is {}.", tname(t)), "like: only(scores, item > 50)").hl("only"));
                }
                self.counted += 1;
                let k = self.counted;
                if let Ty::List(e) = t {
                    self.items.push((k, e));
                    self.over.push((**over).clone());
                }
                let bv = self.ex(body);
                if let Ty::List(_) = t {
                    self.items.pop();
                    self.over.pop();
                }
                self.counted -= 1;
                let bv = q!(bv?);
                if *pick && !matches!(bv.0, Ty::Bool | Ty::Py) {
                    return Err(dg(self.ln, format!("After the comma, `only` needs a check, but this is {}.", tname(bv.0)), "like: only(scores, item > 50)").hl("only"));
                }
                let out = if *pick { t } else {
                    match to_elem(bv.0) {
                        Some(e) => Ty::List(e),
                        None => return Err(dg(self.ln, format!("`each` can't make a list of {}.", tname(bv.0)), "like: each(scores, item * 2)").hl("each")),
                    }
                };
                let bc = if *pick { self.cond(bv, word)? } else { bv.1 };
                let code = if self.js {
                    let slow = bc.contains("await ") || bc.contains('\u{1}');
                    let keep = if *pick { format!("if ({bc}) o{k}.push(it{k});") } else { format!("o{k}.push({bc});") };
                    let go = match t {
                        Ty::List(_) => format!("const l{k} = {oc}, o{k} = []; for (let i{k} = 0; i{k} < l{k}.length; i{k}++) {{ const it{k} = l{k}[i{k}], c{k} = i{k}; {keep} }} return o{k};"),
                        _ => format!("const n{k} = Math.trunc({}), o{k} = []; for (let c{k} = 0; c{k} < n{k}; c{k}++) {{ {keep} }} return o{k};", self.num((t, oc))?),
                    };
                    if slow { format!("(await (async () => {{ {go} }})())") } else { format!("(() => {{ {go} }})()") }
                } else {
                    let keep = if *pick { format!("if {bc} {{ o{k}.push(it{k}.clone()); }}") } else { format!("let x = {bc}; o{k}.push(x);") };
                    match t {
                        Ty::List(_) => format!("{{ let l{k} = {oc}; let mut o{k} = Vec::new(); let mut i{k} = 0usize; loop {{ let it{k} = match l{k}.borrow().get(i{k}) {{ Some(x) => x.clone(), None => break }}; let c{k} = i{k} as f64; i{k} += 1; {keep} }} newlst(o{k}) }}"),
                        _ => format!("{{ let mut o{k} = Vec::new(); for i{k} in 0..upto({}) {{ let c{k} = i{k} as f64; {keep} }} newlst(o{k}) }}", self.num((t, oc))?),
                    }
                };
                Some((out, code))
            }
            Expr::Var(n) if n == "nothing" && !self.assigned.contains(n) && !self.names.iter().any(|x| x.0 == *n) && !self.params.iter().any(|p| p.0 == *n) => Some((Ty::No, if self.js { "null".into() } else { "Th(None)".into() })),
            Expr::Var(n) => {
                if let Some((_, k, e)) = self.names.iter().rev().find(|x| x.0 == *n).cloned() {
                    return Ok(Some(match e {
                        Some(e) => (elem(e), self.rd(format!("it{}", k), elem(e))),
                        None if self.spans.contains(&k) => (Ty::Num, format!("v{}", k)),
                        None => (Ty::Num, format!("c{}", k)),
                    }));
                }
                if let Some(i) = self.params.iter().position(|p| p.0 == *n) {
                    return Ok(self.params[i].1.filter(|t| self.fin || *t != Ty::No).map(|t| (t, self.rd(format!("l_{}", rid(n)), t))));
                }
                if n == "count" && self.counted > 0 && !self.assigned.contains(n) {
                    return Ok(Some((Ty::Num, format!("c{}", self.counted))));
                }
                if n == "item" && !self.assigned.contains(n) {
                    return match self.items.last() {
                        Some(&(k, e)) => Ok(Some((elem(e), self.rd(format!("it{}", k), elem(e))))),
                        None => Err(dg(self.ln, "`item` only works inside a loop over a list.", "like:  loop names   then   print(item)   then   end loop").hl("item")),
                    };
                }
                if !self.assigned.contains(n) {
                    if n == "count" {
                        return Err(dg(self.ln, "`count` only works inside a counting loop.", "use it between  loop 5  and  end loop.").hl("count"));
                    }
                    if n == "int" {
                        return Err(dg(self.ln, "`int` on its own isn't a Lakerek word.", "to ask for a whole number, write  int.input(\"question? \")").hl("int"));
                    }
                    if SHADOW.with(|s| s.borrow().contains(n.as_str())) && SOFT.iter().chain(game_list()).chain(work::list()).any(|b| b.0 == n) {
                        return Err(dg(self.ln, format!("Your program uses `{}` as a name of its own, so the built-in `{}` is switched off.", n, n), format!("give yours another name everywhere, like: my_{}", n)).hl(n));
                    }
                    let cands: Vec<&str> = self.assigned.iter().map(|s| s.as_str()).chain(self.params.iter().map(|p| p.0.as_str())).collect();
                    let d = dg(self.ln, format!("`{}` is used here, but it was never given a value.", n), "").hl(n);
                    return Err(match suggest(n, cands.into_iter()) {
                        Some(s) => Diag { fix: format!("did you mean `{}`?", s), ..d }.swap(&s),
                        None => Diag {
                            fix: format!("give it a value on a line above, like:  {} = 0   (or if you meant the word itself, put it in quotes: \"{}\")", n, n),
                            ..d
                        }
                        .swap(&format!("\"{}\"", n)),
                    });
                }
                self.vars.get(n).filter(|t| self.fin || **t != Ty::No).map(|&t| (t, self.rd(format!("g.v_{}", rid(n)), t)))
            }
            Expr::Not(a) => {
                let of = place_name(a);
                let a = q!(self.ex(a)?);
                if let Ty::Thing(_) = a.0 {
                    return Err(dg(self.ln, "`not` only works on checks, and this is a thing.", format!("to see if there's no thing, write it like: if {} is nothing", of)).hl(&of));
                }
                if a.0 != Ty::Bool && a.0 != Ty::Py {
                    return Err(dg(self.ln, "`not` only works on checks.", "like: not age < 12").hl("not"));
                }
                Some((Ty::Bool, format!("(!{})", self.cond(a, "not")?)))
            }
            Expr::Neg(a) => {
                let a = q!(self.ex(a)?);
                if a.0 == Ty::Py {
                    Some((Ty::Py, format!("py_neg({}, {})", a.1, self.ln)))
                } else {
                    Some((Ty::Num, format!("(-{})", self.num(a)?)))
                }
            }
            // (ages["Sam"] or 0)  and  (names[9] or "nobody"):  what to use when it isn't there
            Expr::Bin("or", l, r) if matches!(&**l, Expr::Index(..)) && self.or_else(l, r)? => {
                let Expr::Index(o, i) = &**l else { unreachable!() };
                let (ov, iv, rv) = (self.ex(o)?.unwrap(), self.ex(i)?, self.ex(r)?.unwrap());
                let (dict, e) = match ov.0 { Ty::Dict(e) => (true, e), Ty::List(e) => (false, e), _ => unreachable!() };
                if e == E::Unknown {
                    return Ok(Some(rv));
                }
                let Some(iv) = iv else { return Ok(None) };
                let Some(m) = merge(elem(e), rv.0) else {
                    return Err(dg(self.ln, format!("What's in here is {}, but after `or` there's {}.", tname(elem(e)), tname(rv.0)), format!("use the same kind for both, like: {}", if elem(e) == Ty::Num { "ages[\"Sam\"] or 0" } else { "names[9] or \"nobody\"" })).hl("or"));
                };
                let alt = self.fit(m, rv, "this")?;
                let k = if dict { self.txt(iv)? } else { self.num(iv)? };
                let code = format!("{}({r}{}, {}{}, {})", if dict { "dget_or" } else { "lget_or" }, ov.1, if dict { self.r() } else { "" }, k, alt, r = self.r());
                Some((m, if m == Ty::Bool { format!("({} || {})", code, alt) } else { code }))
            }
            Expr::Bin(op, l, r) => {
                let words = [&**l, &**r].into_iter().find_map(|e| match e { Expr::Str(s) if !s.contains('{') && s.trim().parse::<f64>().is_err() => Some(s.clone()), _ => None });
                let l = self.ex(l)?;
                let r = self.ex(r)?;
                if let (true, Some(s), Some(a), Some(b)) = (self.fin && matches!(*op, "==" | "!=" | "<" | ">" | "<=" | ">="), words, &l, &r) {
                    if a.0 == Ty::Num || b.0 == Ty::Num {
                        return self.e(format!("This compares a number with the text \"{}\", which isn't a number.", s), if s.is_empty() { "to see if nothing is there yet, compare with 0." } else { "compare it with a number, or check the name on the other side." });
                    }
                }
                let (l, r) = match (l, r) {
                    (Some(l), Some(r)) => (l, r),
                    _ => return Ok(None),
                };
                // function vector.plus other =   makes  a + b  work
                if let Ty::Thing(i) = l.0 {
                    let own = match *op { "+" => "plus", "-" => "minus", "*" => "times", "/" => "over", "%" => "left", "==" | "!=" => "same", "<" | ">" | "<=" | ">=" => "less", _ => "" };
                    let key = format!("{}.{}", self.things[i as usize].0, own);
                    if !own.is_empty() && self.fnames.contains_key(&key) && self.cur.as_deref() != Some(&key) {
                        let (x, y) = if matches!(*op, ">" | "<=") && l.0 == r.0 { (r, l) } else { (l, r) };
                        let Some((t, c)) = self.call_user(&key, vec![Some(x), Some(y)])? else { return Ok(None) };
                        let flip = matches!(*op, "!=" | "<=" | ">=");
                        if flip && t != Ty::Bool {
                            return self.e(format!("`{}` has to give back true or false.", key), "like: return me.score < other.score");
                        }
                        return Ok(Some((t, if flip { format!("(!{})", c) } else { c })));
                    }
                }
                Some(self.bin(op, l, r)?)
            }
            Expr::Call(n, args) if matches!((n.as_str(), args.first()), ("first_where" | "place_where", Some(Expr::Each(..)))) => {
                let was = if n == "first_where" { "only" } else { "each" };
                let say = |s: &str| s.replace(&format!("`{}`", was), &format!("`{}`", n)).replace("like: only(scores, item > 50)", &format!("like: {}(scores, item > 50)", n));
                let v = self.ex(&args[0]).map_err(|d| Diag { msg: say(&d.msg), fix: say(&d.fix), hl: if d.hl.as_deref() == Some(was) { Some(n.clone()) } else { d.hl.clone() }, ..d })?;
                let (t, c) = q!(v);
                if n == "place_where" {
                    return match t {
                        Ty::List(E::Unknown) => Ok(Some((Ty::Num, if self.js { "-1".into() } else { "-1.0_f64".into() }))),
                        Ty::List(E::Bool) => Ok(Some((Ty::Num, if self.js { format!("{}.indexOf(true)", c) } else { format!("({}).borrow().iter().position(|x| *x).map_or(-1.0, |i| i as f64)", c) }))),
                        _ => self.e("After the comma, `place_where` needs a check.", "like: place_where(players, item.name = \"Sam\")"),
                    };
                }
                let other = match args.get(1) {
                    Some(x) => Some(q!(self.ex(x)?)),
                    None => None,
                };
                let Ty::List(e) = t else { unreachable!() };
                if e == E::Unknown {
                    return Ok(match other {
                        Some(o) if self.fin => Some(o),
                        None if self.fin => return self.e("Nothing is ever put in this list, so there's nothing to find.", "add things first, like: add \"Sam\" to names"),
                        _ => None,
                    });
                }
                let t = elem(e);
                let other = match other {
                    None => None,
                    Some(o) => match merge(t, o.0) {
                        Some(_) => Some(o.1),
                        None => return self.e(format!("What's in the list is {}, but the last part, for when nothing fits, is {}.", tname(t), tname(o.0)), "make both the same kind."),
                    },
                };
                let ln = self.ln;
                return Ok(Some((t, match (self.js, other) {
                    (true, o) => format!("$firstOf({}, {}{})", c, ln, o.map_or(String::new(), |o| format!(", {}", o))),
                    (false, Some(o)) => format!("{{ let l = {}; let o = {}; let x = l.borrow().first().cloned(); x.unwrap_or(o) }}", c, o),
                    (false, None) => format!("first_of(&{}, {})", c, ln),
                })));
            }
            Expr::Call(n, args) if n == "together" => return self.together(args),
            Expr::Call(n, args) if matches!((n.as_str(), args.as_slice()), ("read_things" | "read_thing" | "read_csv", [Expr::Str(_), _])) => return self.read_things(n, args),
            Expr::Call(n, args) if n.starts_with("db_") && work::word(n).is_none() && builtin(n).is_some() && !self.fnames.contains_key(n) => return self.database(n, args),
            Expr::Call(n, args) => return self.call(n, args),
            Expr::Index(o, i) => {
                if let Some(e) = self.two_places(o, i)? {
                    return self.ex(&e);
                }
                let ov = self.ex(o)?;
                let iv = self.ex(i)?;
                let (ov, iv) = match (ov, iv) {
                    (Some(a), Some(b)) => (a, b),
                    _ => return Ok(None),
                };
                if let Some(p) = self.row_part(ov.0, o, i)? {
                    return self.ex(&p);
                }
                let ln = self.ln;
                if let Ty::Dict(e) = ov.0 {
                    if e == E::Unknown {
                        if self.fin {
                            return self.e("Nothing is ever put in this dictionary, so there's nothing to take out.", "put things in first, like: ages \"Sam\" = 16");
                        }
                        return Ok(None);
                    }
                    let k = self.txt(iv)?;
                    return Ok(Some((elem(e), format!("dget({r}{}, {r}{}, {})", ov.1, k, ln, r = self.r()))));
                }
                let idx = self.num(iv)?;
                match ov.0 {
                    Ty::List(E::Unknown) => {
                        if self.fin {
                            return self.e("Nothing is ever put in this list, so there's nothing to take out.", "add things first, like: add \"Sam\" to names");
                        }
                        None
                    }
                    Ty::List(e) => Some((elem(e), if self.js { js_get(&ov.1, &idx, ln) } else { format!("lget({}{}, {}, {})", self.r(), ov.1, idx, ln) })),
                    Ty::Text => Some((Ty::Text, format!("tget({}, {}, {})", if self.js { ov.1 } else { lent(&ov.1, &[&idx]) }, idx, ln))),
                    t => {
                        if let (Expr::Var(a), Expr::Var(b)) = (&**o, &**i) {
                            return Err(dg(ln, format!("`{} {}` has two names next to each other, with nothing between them.", a, b), format!("put something between them, like  {a} + {b}   or, to check for either one:  x = {a} or x = {b}"))
                                .hl(&format!("{} {}", a, b)));
                        }
                        return self.e(format!("Only lists and text can be numbered like this, but this is {}.", tname(t)), "make a list first, like: names = list(\"Sam\", \"Alex\")");
                    }
                }
            }
            Expr::Dot(o, name, args) => {
                let ov = self.ex(o)?;
                if let Some((Ty::Thing(i), oc)) = &ov {
                    let key = format!("{}.{}", self.things[*i as usize].0, name.to_lowercase());
                    if self.fnames.contains_key(&key) {
                        let mut vals = vec![ov.clone()];
                        for x in args.as_deref().unwrap_or(&[]) {
                            let v = self.ex(x)?;
                            if let Some((Ty::Unit, _)) = v {
                                return self.unit_err();
                            }
                            vals.push(v);
                        }
                        let want = self.fnames[&key].len();
                        if vals.len() != want {
                            return Err(dg(self.ln, format!("`{}` needs {} input{} but got {}.", name, want - 1, if want == 2 { "" } else { "s" }, vals.len() - 1), "give it the right number of inputs.").hl(name));
                        }
                        let kinds: Vec<Option<Ty>> = vals[1..].iter().map(|v| v.as_ref().map(|v| v.0)).collect();
                        let r = self.call_user(&key, vals)?;
                        self.settle_args(&key, args.as_deref().unwrap_or(&[]), &kinds, 1)?;
                        return Ok(r);
                    }
                    let is_part = self.things[*i as usize].1.iter().any(|p| p.eq_ignore_ascii_case(name));
                    return self.field(*i as usize, oc.clone(), name, args.as_ref().map_or(false, |a| !a.is_empty() || !is_part));
                }
                // names.sorted()   "  hi ".trim().upper()   price.round(2)
                // stock.red  when stock is a dictionary with a "red" in it
                if args.is_none() && matches!(ov, Some((Ty::Dict(_), _))) && !matches!(name.as_str(), "keys" | "length" | "values" | "copy") && SAID.with(|s| s.borrow().contains(name)) {
                    return self.ex(&Expr::Index(o.clone(), b(Expr::Str(name.clone()))));
                }
                if let Some((Ty::Num | Ty::Text | Ty::Bool | Ty::List(_) | Ty::Dict(_), _)) = &ov {
                    let n = name.to_lowercase();
                    if self.fnames.contains_key(&n) || builtin(&n).is_some() {
                        let mut all = vec![(**o).clone()];
                        all.extend(args.iter().flatten().cloned());
                        let want = self.fnames.get(&n).map(|f| f.len() as i32).or(builtin(&n)).unwrap_or(-1);
                        if want >= 0 && want != all.len() as i32 && !(n == "round" && all.len() <= 2) {
                            let like = lib_like(&n).unwrap_or_else(|| example(&n));
                            return Err(dg(self.ln, format!("`{}` needs {} more input{} here, but got {}.", n, want - 1, if want == 2 { "" } else { "s" }, all.len() - 1), if like.is_empty() { "give it the right number of inputs.".to_string() } else { format!("on its own it's written: {}", like) }).hl(&n));
                        }
                        LIB.with(|l| {
                            if let Some(f) = l.borrow().texty.get(&n) {
                                for (a, _) in all.iter_mut().zip(f).filter(|x| *x.1) {
                                    if !matches!(a, Expr::Str(_)) {
                                        *a = Expr::Call("text".into(), vec![std::mem::replace(a, Expr::Num(0.0))]);
                                    }
                                }
                            }
                        });
                        return self.ex(&Expr::Call(n, all));
                    }
                    if self.fin || self.py_mods.is_empty() {
                        let names: Vec<&str> = all_builtins().map(|b| b.0).chain(self.fnames.keys().map(|s| s.as_str())).chain(lib_names().map(|s| -> &str { s })).collect();
                        let d = dg(self.ln, format!("I don't know the word `{}`, so {} can't do that.", name, tname(ov.as_ref().unwrap().0)), "check the spelling of the word after the dot.").hl(name);
                        if let Some(s) = foreign::name_for(&n) {
                            let d = Diag { msg: format!("Lakerek's word for `{}` is `{}`.", name, s), fix: format!("on its own it's written: {}", lib_words().iter().find(|w| w.name == s).map(|w| w.like.split(" -> ").next().unwrap().to_string()).unwrap_or_else(|| example(s))), ..d };
                            return Err(if s == "only" || s == "each" { d } else { d.swap(s) });
                        }
                        return Err(match suggest(&n, names.into_iter()) {
                            Some(s) => d.swap(&s),
                            None => d,
                        });
                    }
                }
                let mut parts = Vec::new();
                let mut known = ov.is_some();
                if let Some(a) = args {
                    for x in a {
                        match self.ex(x)? {
                            Some((Ty::Unit, _)) => return self.unit_err(),
                            // not known yet isn't the same as from Python
                            Some(v) if known => parts.push(self.topy(v)?),
                            Some(_) => {}
                            None => known = false,
                        }
                    }
                }
                if !known {
                    return Ok(None);
                }
                let obj = self.topy(ov.unwrap())?;
                let ln = self.ln;
                if self.js {
                    let f = format!("py_get({}, {:?}, {})", obj, name, ln);
                    return Ok(Some((Ty::Py, match args {
                        None => f,
                        Some(_) => format!("py_call({}, [{}], {})", f, parts.join(", "), ln),
                    })));
                }
                let tail = match args {
                    None => "f".to_string(),
                    Some(_) => format!("py_call(&f, vec![{}], {})", parts.join(", "), ln),
                };
                Some((Ty::Py, format!("{{ let o = {}; let f = py_get(&o, {:?}, {}); {} }}", obj, name, ln, tail)))
            }
        })
    }

    fn two_places(&mut self, o: &Expr, i: &Expr) -> R<Option<Expr>> {
        let Expr::Index(a, c) = i else { return Ok(None) };
        if !matches!(**a, Expr::Var(_)) || !matches!(self.ex(a)?, Some((Ty::Num, _))) {
            return Ok(None);
        }
        Ok(Some(Expr::Index(b(Expr::Index(b(o.clone()), a.clone())), c.clone())))
    }

    // Something says what kind of value a place holds: a variable, a part of a thing, or a spot in a list.
    fn learn(&mut self, place: &Expr, t: Ty) -> R<()> {
        match place {
            Expr::Var(n) => {
                if let Some(i) = self.params.iter().position(|p| p.0 == *n) {
                    let new = self.params[i].1.map_or(Some(t), |old| merge(old, t));
                    if new.is_some() && new != self.params[i].1 {
                        self.params[i].1 = new;
                        if let Some(f) = self.cur.clone() {
                            self.fp.get_mut(&f).unwrap()[i] = new;
                        }
                        self.changed = true;
                    }
                    return Ok(());
                }
                let k = match self.names.iter().rev().find(|x| x.0 == *n) {
                    Some(x) => Some(x.1),
                    None if n == "item" && !self.assigned.contains(n) => self.items.last().map(|x| x.0),
                    None => None,
                };
                if let Some(p) = k.and_then(|k| self.items.iter().position(|x| x.0 == k)) {
                    if let (Some(e), Some(Expr::Var(_) | Expr::Dot(..) | Expr::Index(..))) = (to_elem(t), self.over.get(p)) {
                        let o = self.over[p].clone();
                        let (items, over) = (self.items.split_off(p), self.over.split_off(p));
                        let r = self.learn(&o, Ty::List(e));
                        self.items.extend(items);
                        self.over.extend(over);
                        return r;
                    }
                    return Ok(());
                }
                if let Some(&old) = self.vars.get(n) {
                    if let Some(m) = merge(old, t).filter(|m| *m != old) {
                        self.vars.insert(n.clone(), m);
                        self.changed = true;
                    }
                }
            }
            Expr::Dot(o, f, None) => {
                if let Some((Ty::Thing(i), _)) = self.ex(o)? {
                    let low = f.to_lowercase();
                    if let Some(k) = self.things[i as usize].1.iter().position(|p| p.eq_ignore_ascii_case(&low)) {
                        let old = self.tf[i as usize][k];
                        let new = old.map_or(Some(t), |old| merge(old, t));
                        if new.is_some() && new != old {
                            self.tf[i as usize][k] = new;
                            self.changed = true;
                        }
                    }
                }
            }
            Expr::Index(o, i) => {
                if let Some(e) = self.two_places(o, i)? {
                    return self.learn(&e, t);
                }
                let Some(e) = to_elem(t) else { return Ok(()) };
                match self.ex(o)? {
                    Some((Ty::List(_), _)) => return self.learn(o, Ty::List(e)),
                    Some((Ty::Dict(_), _)) => return self.learn(o, Ty::Dict(e)),
                    _ => {}
                }
            }
            Expr::Call(n, a) if n == "list" || n == "grid" => {
                if let Ty::List(e) = t {
                    let t = elem(e);
                    if n == "list" && e != E::Unknown {
                        for x in a {
                            self.learn(x, t)?;
                        }
                    }
                }
            }
            Expr::Call(n, _) if self.fr.contains_key(n) => {
                if let Some(old) = self.fr[n] {
                    if let Some(m) = merge(old, t).filter(|m| *m != old) {
                        self.fr.insert(n.clone(), Some(m));
                        self.changed = true;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
    // value `e` of kind `got` goes where `want` lives: an empty list there or here learns what it holds
    fn settle(&mut self, e: &Expr, got: Ty, want: Ty) -> R<()> {
        match merge(got, want) {
            Some(m) if m != got => self.learn(e, m),
            _ => Ok(()),
        }
    }
    // a value going into a list or dictionary (kind `c`) that lives at `place`
    fn into_place(&mut self, place: &Expr, c: Ty, v: &(Ty, String), from: &Expr) -> R<()> {
        let (e, dict) = match c { Ty::List(e) => (e, false), Ty::Dict(e) => (e, true), _ => return Ok(()) };
        let name = place_name(place);
        let Some(ve) = to_elem(v.0) else {
            return self.e(format!("This can hold numbers, text, true/false, things or lists, but this is {}.", tname(v.0)), "wrap it in number( ) or text( ) first.");
        };
        let Some(m) = merge_e(e, ve) else {
            if ve == E::No || e == E::No {
                return Err(self.no_way(if e == E::No { v.0 } else { elem(e) }));
            }
            return Err(dg(self.ln, format!("`{}` is {}, but this is {}.", name, tname(c), tname(v.0)), format!("only put {} in `{}`.", tname(elem(e)), name)).hl(name.split(['[', '.']).next().unwrap_or("")));
        };
        if m != e {
            self.learn(place, if dict { Ty::Dict(m) } else { Ty::List(m) })?;
        }
        if m != ve {
            self.learn(from, elem(m))?;
        }
        Ok(())
    }

    // in proven code, whole numbers past 2^53 stop the program instead of losing digits
    fn exact(&self, code: String) -> String {
        if self.guard.is_none() && decimals_on() {
            return format!("snap({})", code);
        }
        match &self.guard {
            Some(g) => format!("xq_{}({}, {})", g, code, self.ln),
            None => code,
        }
    }

    fn bin(&self, op: &str, l: (Ty, String), r: (Ty, String)) -> R<(Ty, String)> {
        if l.0 == Ty::Unit || r.0 == Ty::Unit {
            return self.unit_err();
        }
        let ln = self.ln;
        // if p is nothing
        if (l.0 == Ty::No || r.0 == Ty::No) && l.0 != Ty::Py && r.0 != Ty::Py && !(op == "has" && matches!(l.0, Ty::List(E::Thing(_) | E::No))) {
            let other = if l.0 == Ty::No { r.0 } else { l.0 };
            return match (op, other) {
                ("==" | "!=", Ty::Thing(i)) => {
                    let of = |v: (Ty, String)| if v.0 == Ty::No && !self.js { format!("Th::<T{}>(None)", i) } else { v.1 };
                    Ok((Ty::Bool, format!("({} {} {})", of(l), op, of(r))))
                }
                ("==" | "!=", Ty::No) => Ok((Ty::Bool, (op == "==").to_string())),
                ("==" | "!=", t) => Err(self.no_way(t)),
                _ => Err(dg(ln, format!("`nothing` can't be used with `{}`.", op), "it's only for checking if there's a thing, like: if p is nothing").hl("nothing")),
            };
        }
        if op == "has" {
            return match (l.0, r.0) {
                (Ty::List(e), t) if e != E::Unknown && to_elem(t).and_then(|x| merge_e(e, x)).is_some() => Ok((Ty::Bool, format!("lhas({}{}, {}{})", self.r(), l.1, self.r(), r.1))),
                (Ty::List(E::Unknown), _) => Ok((Ty::Bool, "false".into())),
                (Ty::List(_), t) => self.e(format!("This is {}, so it can't have {} in it.", tname(l.0), tname(t)), "check for the same kind of thing the list holds."),
                (Ty::Text, _) => {
                    let what = self.txt(r)?;
                    Ok((Ty::Bool, if self.js { format!("thas({}, {})", l.1, what) } else { format!("thas({}, {})", lent(&l.1, &[&what]), lent(&what, &[&l.1])) }))
                }
                (Ty::Dict(_), _) => Ok((Ty::Bool, format!("dhas({}{}, {}{})", self.r(), l.1, self.r(), self.txt(r)?))),
                _ => self.e("`has` checks what's inside a list or some text.", "like: if names has \"Sam\"   or   if word has \"a\""),
            };
        }
        // two lists are equal when they hold the same things in the same order
        if let (Ty::List(a), Ty::List(b), "==" | "!=") = (l.0, r.0, op) {
            if merge_e(a, b).is_none() {
                return self.e(format!("These lists hold different kinds of things: {} and {}.", tname(l.0), tname(r.0)), "compare lists that hold the same kind of thing.");
            }
            if a == E::Unknown && b == E::Unknown {
                return Ok((Ty::Bool, format!("{}", op == "==")));
            }
            if (a == E::Unknown) != (b == E::Unknown) {
                // one of them never gets anything put in it: they're the same when the other is empty too
                let c = if a == E::Unknown { r.1 } else { l.1 };
                let c = if self.js { format!("(({}).length === 0)", c) } else { format!("(llen(&({})) == 0.0)", c) };
                return Ok((Ty::Bool, if op == "==" { c } else { format!("(!{})", c) }));
            }
            return Ok((Ty::Bool, if self.js { format!("{}leq({}, {})", if op == "!=" { "!" } else { "" }, l.1, r.1) } else { format!("{}same(&({}), &({}))", if op == "!=" { "!" } else { "" }, l.1, r.1) }));
        }
        // [1, 2] + [3]  is a new list with everything in it
        if let (Ty::List(a), Ty::List(b), "+") = (l.0, r.0, op) {
            let Some(m) = merge_e(a, b) else {
                return self.e(format!("These lists hold different kinds of things: {} and {}.", tname(l.0), tname(r.0)), "a list holds one kind of thing, so only join lists that hold the same kind.");
            };
            return Ok((Ty::List(m), match (a == E::Unknown, b == E::Unknown) {
                _ if self.js => format!("[...{}, ...{}]", l.1, r.1),
                (true, false) => format!("lpart(&({}), 1.0, f64::MAX)", r.1),
                (false, true) => format!("lpart(&({}), 1.0, f64::MAX)", l.1),
                (true, true) => l.1,
                _ => format!("lcat(&({}), &({}))", l.1, r.1),
            }));
        }
        if op == "+" && matches!(l.0, Ty::List(_)) && to_elem(r.0).is_some() {
            return self.e("To put something in a list, write `add`.", "like: add \"Sam\" to names");
        }
        if matches!(l.0, Ty::List(_)) || matches!(r.0, Ty::List(_)) {
            return self.e("Lists can't be used with this sign.", "use one thing from the list, like: names 1   or check with  has.");
        }
        if matches!(l.0, Ty::Dict(_)) || matches!(r.0, Ty::Dict(_)) {
            return self.e("Dictionaries can't be used with this sign.", "use one thing from it, like: ages \"Sam\"   or check with  has.");
        }
        if matches!(l.0, Ty::Thing(_)) || matches!(r.0, Ty::Thing(_)) {
            if l.0 == r.0 && (op == "==" || op == "!=") {
                if self.js && (self.is_row(l.0) || self.is_rec(l.0)) {
                    return Ok((Ty::Bool, format!("({}$eq({}, {}))", if op == "!=" { "!" } else { "" }, l.1, r.1)));
                }
                return Ok((Ty::Bool, format!("({} {} {})", l.1, op, r.1)));
            }
            return self.e("Things can only be checked with = or !=, to see if they're the same thing.", "to compare a part, write it like: if p.health < 10");
        }
        let is_cmp = matches!(op, "==" | "!=" | "<" | ">" | "<=" | ">=");
        if (l.0 == Ty::Py || r.0 == Ty::Py) && !(op == "+" && (l.0 == Ty::Text || r.0 == Ty::Text)) {
            if op == "and" || op == "or" {
                let j = if op == "and" { "&&" } else { "||" };
                return Ok((Ty::Bool, format!("({} {} {})", self.cond(l, op)?, j, self.cond(r, op)?)));
            }
            if is_cmp {
                let k = match op { "<" => 0, "<=" => 1, "==" => 2, "!=" => 3, ">" => 4, _ => 5 };
                return Ok((Ty::Bool, format!("py_cmp({}, {}, {}, {})", k, self.topy(l)?, self.topy(r)?, ln)));
            }
            return Ok((Ty::Py, format!("py_op({:?}, {}, {}, {})", op, self.topy(l)?, self.topy(r)?, ln)));
        }
        Ok(match op {
            "+" => {
                if l.0 == Ty::Text || r.0 == Ty::Text {
                    (Ty::Text, if self.js { format!("({} + {})", self.txt(l)?, self.txt(r)?) } else { format!("cat({}, &{})", self.txt(l)?, self.txt(r)?) })
                } else {
                    (Ty::Num, self.exact(format!("({} + {})", self.num(l)?, self.num(r)?)))
                }
            }
            "*" if l.0 == Ty::Text && r.0 == Ty::Num => (Ty::Text, format!("times_text({r}{}, {})", l.1, r.1, r = self.r())),
            "-" | "*" => (Ty::Num, self.exact(format!("({} {} {})", self.num(l)?, op, self.num(r)?))),
            "/" if decimals_on() => (Ty::Num, format!("snap(div({}, {}, {}))", self.num(l)?, self.num(r)?, ln)),
            "%" if decimals_on() => (Ty::Num, format!("rem_snap({}, {}, {})", self.num(l)?, self.num(r)?, ln)),
            "/" => (Ty::Num, format!("div({}, {}, {})", self.num(l)?, self.num(r)?, ln)),
            "%" => (Ty::Num, format!("rem({}, {}, {})", self.num(l)?, self.num(r)?, ln)),
            // name or "friend":  the second one when the first is empty
            "or" if l.0 == Ty::Text && r.0 == Ty::Text => (Ty::Text, format!("or_text({}, {})", l.1, r.1)),
            "and" | "or" => {
                if l.0 != Ty::Bool || r.0 != Ty::Bool {
                    return Err(dg(ln, format!("`{}` joins two checks.", op), format!("like: age > 12 {} age < 20", op)).hl(op));
                }
                (Ty::Bool, format!("({} {} {})", l.1, if op == "and" { "&&" } else { "||" }, r.1))
            }
            _ => {
                if l.0 == Ty::Bool || r.0 == Ty::Bool {
                    if l.0 != r.0 || !(op == "==" || op == "!=") {
                        return self.e("true/false can only be checked with = or !=.", "like: if happy = true");
                    }
                    (Ty::Bool, format!("({} {} {})", l.1, op, r.1))
                } else if l.0 == Ty::Text && r.0 == Ty::Text {
                    (Ty::Bool, format!("({} {} {})", l.1, op, r.1))
                } else {
                    (Ty::Bool, format!("({} {} {})", self.num(l)?, op, self.num(r)?))
                }
            }
        })
    }

    // is this  place or value,  and not two checks?
    fn or_else(&mut self, l: &Expr, r: &Expr) -> R<bool> {
        let Expr::Index(o, _) = l else { return Ok(false) };
        let (Some(ov), Some(rv)) = (self.ex(o)?, self.ex(r)?) else { return Ok(false) };
        let (Ty::Dict(e) | Ty::List(e)) = ov.0 else { return Ok(false) };
        Ok(rv.0 != Ty::Py && rv.0 != Ty::Unit && if e == E::Bool || e == E::Unknown && rv.0 == Ty::Bool { matches!(r, Expr::Bool(_)) } else { true })
    }

    // a function from a C, C++, Rust or JavaScript file
    fn foreign(&mut self, n: &str, f: &native::Foreign, vals: Vec<V>) -> R<V> {
        use native::K;
        let file = native::FILES.with(|x| x.borrow()[f.file].clone());
        let short = file.path.file_name().map_or(String::new(), |x| x.to_string_lossy().into());
        if file.lang == "js" && !self.js && !page_on() && !browser_on() {
            return Err(dg(self.ln, format!("{} is JavaScript, and that only runs on pages.", short), "make a page:  lakerek web file.lak   or use a C, C++, Rust or Python file here.").hl(n));
        }
        if file.lang != "js" && (self.js || page_on() || browser_on()) {
            return Err(dg(self.ln, format!("{} has to be made for a computer, so it can't run on a page or in the cloud.", short), "use it in a program:  lakerek run file.lak   or use a JavaScript file here.").hl(n));
        }
        let gives = match f.gives {
            K::Num => Ty::Num,
            K::Bool => Ty::Bool,
            K::Text => Ty::Text,
            K::Nums => Ty::List(E::Num),
            K::Texts => Ty::List(E::Text),
            _ => Ty::Unit,
        };
        if vals.iter().any(|v| v.is_none()) {
            return Ok(Some((gives, "todo__".into())).filter(|_| !self.fin));
        }
        let mut parts = Vec::new();
        for (v, i) in vals.into_iter().map(|v| v.unwrap()).zip(&f.inputs) {
            let need = |c: &Self, w: &str, x: &str| Err(dg(c.ln, format!("`{}` needs {} here, but this is {}.", n, w, tname(v.0)), x.to_string()).hl(n));
            parts.push(match i.kind {
                K::Num => self.num(v)?,
                K::Text => self.txt(v)?,
                K::Bool => if v.0 == Ty::Bool { v.1 } else { return need(self, "yes or no", "like: yes   or a check, like: age > 12") },
                K::Nums => if merge(v.0, Ty::List(E::Num)).is_some() { if self.js { v.1 } else { format!("({}).clone()", v.1) } } else { return need(self, "a list of numbers", "like: [4, 8, 2]") },
                K::Texts => if merge(v.0, Ty::List(E::Text)).is_some() { if self.js { v.1 } else { format!("({}).clone()", v.1) } } else { return need(self, "a list of text", "like: [\"Sam\", \"Jo\"]") },
                _ => v.1,
            });
        }
        native::USED.with(|u| u.borrow_mut().insert(n.to_string()));
        let call = if file.lang == "js" { format!("native_{}.{}({})", f.file, f.name, parts.join(", ")) } else { format!("nf_{}({})", n, parts.join(", ")) };
        Ok(Some((gives, match (file.lang, f.gives) {
            ("js", K::Num) => format!("Number({})", call),
            ("js", K::Text) => format!("String({})", call),
            ("js", K::Bool) => format!("Boolean({})", call),
            _ => call,
        })))
    }
    fn call(&mut self, n: &str, args: &[Expr]) -> R<V> {
        if builtin(n).is_some() && n.contains(MARK) {
            let soft = SHADOW.with(|s| s.borrow_mut().remove(plain(n)));
            let out = self.call(plain(n), args);
            if soft {
                SHADOW.with(|s| s.borrow_mut().insert(plain(n).to_string()));
            }
            return out;
        }
        let mut vals: Vec<V> = Vec::new();
        if n == "either__" {
            let c = self.ex(&args[0])?;
            let (x, y) = (self.ex(&args[1])?, self.ex(&args[2])?);
            let Some(c) = c else { return Ok(None) };
            let c = self.cond(c, "if")?;
            return match (x, y) {
                (Some(x), Some(y)) if (x.0 == y.0 || matches!((x.0, y.0), (Ty::Thing(_), Ty::No) | (Ty::No, Ty::Thing(_)))) && x.0 != Ty::Unit => Ok(Some((if x.0 == Ty::No { y.0 } else { x.0 }, if self.js { format!("({} ? {} : {})", c, x.1, y.1) } else { format!("(if {} {{ {} }} else {{ {} }})", c, x.1, y.1) }))),
                (Some(x), Some(y)) => Err(dg(self.ln, format!("This `if` gives {} one way and {} the other.", tname(x.0), tname(y.0)), "both sides need the same kind of value.").hl("if")),
                (Some(x), None) | (None, Some(x)) => Ok(Some(x)),
                _ => Ok(None),
            };
        }
        for a in args {
            let v = self.ex(a)?;
            if let Some((Ty::Unit, _)) = v {
                // print(sort(names)):  sort changes the list and gives nothing back
                if let Expr::Call(x, _) = a {
                    if let Some((_, now)) = [("sort", "sorted"), ("reverse", "flipped"), ("shuffle", "mixed_up")].iter().find(|w| w.0 == x) {
                        return Err(dg(self.ln, format!("`{}` changes the list itself, and doesn't give anything back.", x), format!("`{}` gives back a new list, like: {}(names)", now, now)).hl(x).swap(now));
                    }
                }
                return Err(dg(self.ln, format!("Something inside `{}( )` doesn't give back a value.", n), "only functions that use  return  give back a value.").hl(n));
            }
            if let (Some((Ty::Thing(i), _)), "text" | "print") = (&v, n) {
                let key = format!("{}.text", self.things[*i as usize].0);
                if self.fnames.contains_key(&key) && self.cur.as_deref() != Some(&key) {
                    let v = self.call_user(&key, vec![v])?;
                    if matches!(v, Some((Ty::Unit, _))) {
                        return Err(dg(self.ln, format!("`{}` has to give back the words to show.", key), "like: return me.name").hl(n));
                    }
                    vals.push(v);
                    continue;
                }
            }
            vals.push(v);
        }
        if let Some(f) = native::find(n).filter(|_| builtin(n).is_none() && !self.fnames.contains_key(n)) {
            return self.foreign(n, &f, vals);
        }
        let kinds: Vec<Option<Ty>> = vals.iter().map(|v| v.as_ref().map(|v| v.0)).collect();
        if builtin(n).is_some() {
            if vals.iter().any(|v| v.is_none()) {
                return Ok(None);
            }
            let mut a: Vec<(Ty, String)> = vals.into_iter().map(|v| v.unwrap()).collect();
            let one = |a: &mut Vec<(Ty, String)>| a.remove(0);
            let r = self.r();
            if self.js {
                if let Some(v) = self.call_js(n, &mut a)? {
                    return Ok(Some(v));
                }
            }
            return Ok(Some(match n {
                "print" => {
                    let mut s = String::from("{ let mut s = String::new();");
                    for (i, v) in a.into_iter().enumerate() {
                        if i > 0 {
                            s.push_str(" s.push(' ');");
                        }
                        s.push_str(&format!(" s.push_str(&{});", self.txt(v)?));
                    }
                    s.push_str(" say(s); }");
                    (Ty::Unit, s)
                }
                "ask" | "input" => {
                    let p = if a.is_empty() { "String::new()".to_string() } else { self.txt(one(&mut a))? };
                    (Ty::Text, self.keeps("keep(g)", if self.tasks { format!("{{ let p = {}; let away = Away::go(false); let s = ask(p); away.back(g); s }}", p) } else { format!("ask({})", p) }))
                }
                "int.input" => {
                    let p = if a.is_empty() { "String::new()".to_string() } else { self.txt(one(&mut a))? };
                    (Ty::Num, self.keeps("keep(g)", if self.tasks { format!("{{ let p = {}; let away = Away::go(false); let n = ask_int(p, {}); away.back(g); n }}", p, self.ln) } else { format!("ask_int({}, {})", p, self.ln) }))
                }
                "whole" => {
                    let x = self.num(one(&mut a))?;
                    (Ty::Bool, format!("is_whole({})", x))
                }
                "before" => {
                    if !self.in_spec {
                        return Err(dg(self.ln, "`before` only works in  promise,  always  and  prove  lines.", "to use an old value in your program, save it in a variable first.").hl("before"));
                    }
                    one(&mut a)
                }
                "min" | "max" => {
                    let x = self.num(one(&mut a))?;
                    let y = self.num(one(&mut a))?;
                    (Ty::Num, format!("{}2({}, {})", n, x, y))
                }
                "power" => {
                    let x = self.num(one(&mut a))?;
                    let y = self.num(one(&mut a))?;
                    (Ty::Num, self.exact(format!("power({}, {})", x, y)))
                }
                "ceiling" => (Ty::Num, format!("ceiling({})", self.num(one(&mut a))?)),
                "lw_math" => {
                    let k = self.num(one(&mut a))?;
                    (Ty::Num, format!("lw_math({}, {}, {})", k, self.num(one(&mut a))?, self.ln))
                }
                // clear names
                "lw_empty" => {
                    let v = one(&mut a);
                    match v.0 {
                        Ty::List(_) => (Ty::Unit, if self.js { format!("{}.length = 0", v.1) } else { format!("({}).borrow_mut().clear()", v.1) }),
                        Ty::Dict(_) => (Ty::Unit, if self.js { format!("{}.clear()", v.1) } else { format!("dempty(&{})", v.1) }),
                        t => return self.e(format!("`clear` empties a list or a dictionary, but this is {}.", tname(t)), "to empty some text, write it like: name = \"\""),
                    }
                }
                "lw_code" => (Ty::Num, format!("lw_code({r}{})", self.txt(one(&mut a))?)),
                "lw_char" => (Ty::Text, format!("lw_char({})", self.num(one(&mut a))?)),
                "lw_bytes" => (Ty::List(E::Num), format!("lw_bytes({r}{})", self.txt(one(&mut a))?)),
                "lw_unbytes" => {
                    let l = one(&mut a);
                    if merge(l.0, Ty::List(E::Num)).is_none() {
                        return self.e("This needs a list of numbers.", "like: [72, 105]");
                    }
                    (Ty::Text, format!("lw_unbytes({r}{})", l.1))
                }
                "clamp" | "mix" => {
                    let (x, y, z) = (self.num(one(&mut a))?, self.num(one(&mut a))?, self.num(one(&mut a))?);
                    (Ty::Num, format!("{}3({}, {}, {})", n, x, y, z))
                }
                "angle" => {
                    let (x, y) = (self.num(one(&mut a))?, self.num(one(&mut a))?);
                    (Ty::Num, format!("angle({}, {})", x, y))
                }
                "clock" => (Ty::Num, "(seconds() * 1000.0)".into()),
                "fill" => {
                    let k = self.num(one(&mut a))?;
                    let v = one(&mut a);
                    let Some(e) = to_elem(v.0) else {
                        return self.e(format!("A list can't be filled with {}.", tname(v.0)), "like: fill(100, 0)");
                    };
                    (Ty::List(e), if self.js { format!("lfill({}, {}, {})", k, v.1, self.ln) } else { format!("lfill({}, {}, {})", k, v.1, self.ln) })
                }
                "roundbox" => {
                    for (i, v) in a.into_iter().enumerate() {
                        if i < 5 { self.num(v)?; } else { self.txt(v)?; }
                    }
                    (Ty::Unit, "()".into())
                }
                _ if work::word(n).is_some() => work::code(self, n, a)?,
                _ if game_word(n).is_some() => {
                    let (_, sig, out, how) = *game_word(n).unwrap();
                    let least = sig.chars().filter(|c| c.is_lowercase()).count();
                    if a.len() < least || a.len() > sig.len() {
                        return self.e(format!("`{}` needs {} thing{} after it.", n, if least == sig.len() { least.to_string() } else { format!("{} to {}", least, sig.len()) }, if sig.len() == 1 { "" } else { "s" }), format!("like: {}", how));
                    }
                    let mut code = Vec::new();
                    for (c, v) in sig.to_lowercase().chars().zip(a.into_iter()) {
                        code.push(match c {
                            'n' => self.num(v)?,
                            't' => self.txt(v)?,
                            'y' if v.0 == Ty::Bool => v.1,
                            'y' => return self.e(format!("`{}` needs yes or no here, but this is {}.", n, tname(v.0)), format!("like: {}", how)),
                            'w' => match v.0 {
                                Ty::List(E::Text | E::Unknown) => v.1,
                                t => return self.e(format!("`{}` needs a list of text here, but this is {}.", n, tname(t)), format!("like: {}", how)),
                            },
                            _ => match v.0 {
                                Ty::List(E::Num | E::Unknown) => v.1,
                                t => return self.e(format!("`{}` needs a list of numbers here, but this is {}.", n, tname(t)), format!("like: {}", how)),
                            },
                        });
                    }
                    let (t, dummy) = match out { 'L' => (Ty::List(E::Num), "newlst(Vec::<f64>::new())"), 'W' => (Ty::List(E::Text), "newlst(Vec::<String>::new())"), 'T' => (Ty::Text, "String::new()"), 'n' => (Ty::Num, "0.0_f64"), 't' => (Ty::Text, "String::new()"), 'y' => (Ty::Bool, "false"), _ => (Ty::Unit, "()") };
                    code.insert(0, self.ln.to_string());
                    (t, if self.js && out.is_uppercase() { format!("(await x_{}({}))", n, code.join(", ")) } else if self.js { format!("x_{}({})", n, code.join(", ")) } else { dummy.to_string() })
                }
                "seconds" => (Ty::Num, "seconds()".into()),
                "upper" | "lower" | "trim" => (Ty::Text, format!("t{}({r}{})", n, self.txt(one(&mut a))?)),
                "find" => {
                    let v = one(&mut a);
                    let x = one(&mut a);
                    match v.0 {
                        Ty::List(E::Unknown) => (Ty::Num, if self.js { "-1".into() } else { "-1.0_f64".into() }),
                        Ty::List(e) if to_elem(x.0).and_then(|x| merge_e(e, x)).is_some() => (Ty::Num, format!("lfind({r}{}, {r}{})", v.1, x.1)),
                        Ty::Text => (Ty::Num, format!("tfind({r}{}, {r}{})", v.1, self.txt(x)?)),
                        t => return self.e(format!("`find` looks for something in a list or text, but this looks for {} in {}.", tname(x.0), tname(t)), "like: find(names, \"Sam\")   gives its place, or -1"),
                    }
                }
                "sum" | "average" | "biggest" | "smallest" => {
                    let v = one(&mut a);
                    match v.0 {
                        Ty::List(E::Num) if decimals_on() => (Ty::Num, format!("snap(l{}({r}{}, {}))", n, v.1, self.ln)),
                        Ty::List(E::Num) => (Ty::Num, format!("l{}({r}{}, {})", n, v.1, self.ln)),
                        Ty::List(E::Unknown) if n == "sum" => (Ty::Num, if self.js { "0".into() } else { "0.0_f64".into() }),
                        Ty::List(E::Unknown) => (Ty::Num, if self.js { format!("l{}([], {})", n, self.ln) } else { format!("l{}(&newlst(Vec::<f64>::new()), {})", n, self.ln) }),
                        t => return self.e(format!("`{}` needs a list of numbers, but this is {}.", n, tname(t)), format!("like: {}([4, 8, 2])", n)),
                    }
                }
                "unique" | "shuffle" => {
                    let v = one(&mut a);
                    match v.0 {
                        Ty::List(E::Unknown) if n == "shuffle" => (Ty::Unit, if self.js { "0".into() } else { "()".into() }),
                        Ty::List(E::Unknown) => v,
                        Ty::List(_) => (if n == "unique" { v.0 } else { Ty::Unit }, format!("l{}({r}{})", n, v.1)),
                        t => return self.e(format!("`{}` works on a list, but this is {}.", n, tname(t)), format!("like: {}", example(n))),
                    }
                }
                "take" => {
                    let v = one(&mut a);
                    let i = self.num(one(&mut a))?;
                    match v.0 {
                        Ty::List(E::Unknown) if !self.fin => return Ok(None),
                        Ty::List(e) => (elem(e), format!("ltake({r}{}, {}, {})", v.1, i, self.ln)),
                        t => return self.e(format!("`take` takes something out of a list, but this is {}.", tname(t)), "like: card = take(cards, 0)"),
                    }
                }
                "insert" => {
                    let l = one(&mut a);
                    let i = self.num(one(&mut a))?;
                    let v = one(&mut a);
                    if !matches!(l.0, Ty::List(_)) {
                        return self.e(format!("`insert` puts something in a list, but this is {}.", tname(l.0)), "like: insert(names, 0, \"Sam\")");
                    }
                    self.into_place(&args[0], l.0, &v, &args[2])?;
                    (Ty::Unit, format!("linsert({r}{}, {}, {}, {})", l.1, i, v.1, self.ln))
                }
                "copy" => {
                    let v = one(&mut a);
                    match v.0 {
                        Ty::List(_) | Ty::Dict(_) if self.js => (v.0, format!("dup({})", v.1)),
                        Ty::List(E::Unknown) => v,
                        Ty::List(_) | Ty::Dict(_) => (v.0, format!("({}).dup()", v.1)),
                        Ty::Thing(_) if self.js => (v.0, format!("dup_thing({}, {})", v.1, self.ln)),
                        Ty::Thing(_) => (v.0, format!("{{ let o = {}; let c = o.get({}).parts(); mkth(c) }}", v.1, self.ln)),
                        _ => v,
                    }
                }
                "open_database" => (Ty::Unit, if self.js { "".to_string() } else { format!("open_database(&{}, {})", self.txt(one(&mut a))?, self.ln) }),
                "close_database" => (Ty::Unit, if self.js { "".to_string() } else { "close_database()".to_string() }),
                "grid" => {
                    let w = self.num(one(&mut a))?;
                    let h = self.num(one(&mut a))?;
                    let v = one(&mut a);
                    let Some(e) = to_elem(v.0) else {
                        return self.e(format!("A grid can't be filled with {}.", tname(v.0)), "like: grid(8, 8, 0)");
                    };
                    (Ty::List(to_elem(Ty::List(e)).unwrap()), format!("lgrid({}, {}, {}, {})", w, h, v.1, self.ln))
                }
                "tan" => (Ty::Num, format!("tan_deg({})", self.num(one(&mut a))?)),
                "code" => (Ty::Num, format!("code_of({r}{}, {})", self.txt(one(&mut a))?, self.ln)),
                "letter" => (Ty::Text, format!("letter_of({}, {})", self.num(one(&mut a))?, self.ln)),
                "people" => (Ty::Num, if self.js { "$people()".into() } else { "1.0_f64".into() }),
                "starts" | "ends" => {
                    let x = self.txt(one(&mut a))?;
                    let y = self.txt(one(&mut a))?;
                    let w = if n == "starts" { "With" } else { "sWith" };
                    (Ty::Bool, if self.js { format!("{}.{}{}({})", x, if n == "starts" { "starts" } else { "end" }, w, y) } else { format!("({}).{}_with(&*({}))", x, n, y) })
                }
                "json" => {
                    let v = one(&mut a);
                    let code = match v.0 {
                        Ty::Py => return self.e("Python values can't be turned into JSON here.", "turn it into a Lakerek value first, like: text(x)"),
                        Ty::Unit => return self.e("There's no value here to turn into JSON.", "like: json(names)"),
                        Ty::List(E::Unknown) if v.1.starts_with("newlst(") => "String::from(\"[]\")".to_string(),
                        _ if self.js => format!("tojson({})", v.1),
                        _ => format!("({}).js()", v.1),
                    };
                    (Ty::Text, code)
                }
                "csv" => {
                    let v = one(&mut a);
                    if !matches!(v.0, Ty::List(_)) {
                        return self.e(format!("`csv` makes a spreadsheet out of a list, but this is {}.", tname(v.0)), "like: save(\"orders.csv\", csv(orders))");
                    }
                    if v.0 == Ty::List(E::Unknown) {
                        (Ty::Text, if self.js { "\"\"".into() } else { "String::new()".into() })
                    } else {
                        (Ty::Text, if self.js { format!("$csvOut({})", v.1) } else { format!("csv_out(&({}).js())", v.1) })
                    }
                }
                "dig" | "dig_all" => {
                    let x = self.txt(one(&mut a))?;
                    let y = self.txt(one(&mut a))?;
                    (if n == "dig" { Ty::Text } else { Ty::List(E::Text) }, format!("{}({r}{}, {r}{}, {})", n, x, y, self.ln))
                }
                "fetch" | "send" => {
                    let u = self.txt(one(&mut a))?;
                    let data = if n == "send" {
                        let v = one(&mut a);
                        if matches!(v.0, Ty::Py | Ty::Unit) {
                            return self.e("`send` needs something to send.", "like: send(\"https://example.com/scores\", score)");
                        }
                        Some(if v.0 == Ty::Text { format!("as_json({})", v.1) } else if self.js { format!("tojson({})", v.1) } else { format!("({}).js()", v.1) })
                    } else {
                        None
                    };
                    let key = if a.is_empty() { None } else { Some(self.txt(one(&mut a))?) };
                    if key.is_some() && self.js && !cloud_on() {
                        return self.e("Anyone can read what's inside a page, so a secret key isn't safe here.", "do this part in your server program, and let the page ask your server.");
                    }
                    (Ty::Text, match (self.js, data) {
                        (true, d) => format!("(await web_get({}, {}, {}, {}))", u, d.unwrap_or("null".into()), self.ln, key.unwrap_or("\"\"".into())),
                        (false, d) => format!("{{ let u = {}; let d = {}; let k = {}; let away = Away::go(true); let r = web_get(&u, d, &k, {}); away.back(g); r }}", u, d.map_or("None".into(), |d| format!("Some({})", d)), key.unwrap_or("String::new()".into()), self.ln),
                    })
                }
                "request" | "try_request" => {
                    let how = self.txt(one(&mut a))?;
                    let u = self.txt(one(&mut a))?;
                    let v = one(&mut a);
                    let data = match v.0 {
                        Ty::Text => v.1,
                        Ty::Py | Ty::Unit => return self.e("`request` needs text to send, or \"\" for nothing.", "like: json(score)"),
                        _ if self.js => format!("tojson({})", v.1),
                        _ => format!("({}).js()", v.1),
                    };
                    let heads = one(&mut a);
                    if !matches!(heads.0, Ty::Dict(E::Text | E::Unknown)) {
                        return self.e("The last part of `request` is a dictionary of text: what goes along with the question.", "like: dictionary(\"apikey\", key)");
                    }
                    (Ty::Text, if self.js {
                        format!("(await web_request({}, {}, {}, {}, {}))", how, u, data, heads.1, self.ln)
                    } else {
                        format!("{{ let m = {}; let u = {}; let d = {}; let h: Vec<(String, String)> = {{ let h: Dct<String> = {}; let k = dkeys(&h); let k = k.borrow().clone(); k.into_iter().map(|k| {{ let v = h.borrow().0.iter().find(|p| *p.0 == *k).map(|p| p.1.clone()).unwrap_or_default(); (k, v) }}).collect() }}; let away = Away::go(true); let r = {}(&m, &u, &d, &h, {}); away.back(g); r }}", how, u, data, heads.1, if n == "try_request" { "try_request" } else { "web_request" }, self.ln)
                    })
                }
                "env" => (Ty::Text, format!("env_get({r}{})", self.txt(one(&mut a))?)),
                "setting" if a.is_empty() || a.len() > 2 => return self.e("`setting` takes the setting's name, and what to use when there isn't one.", "like: setting(\"PORT\", \"8080\")"),
                "setting" => {
                    if a.len() == 1 {
                        a.push((Ty::Text, if self.js { "\"\\u0001\"".into() } else { "String::from(\"\\u{1}\")".into() }));
                    }
                    let n = self.txt(one(&mut a))?;
                    let d = self.txt(one(&mut a))?;
                    (Ty::Text, format!("setting({r}{}, {r}{}, {})", n, d, self.ln))
                }
                "write_log" => {
                    let k = self.txt(one(&mut a))?;
                    let t = self.txt(one(&mut a))?;
                    (Ty::Unit, format!("write_log({r}{}, {r}{})", k, t))
                }
                "log_to" => (Ty::Unit, format!("log_to({r}{}, {})", self.txt(one(&mut a))?, self.ln)),
                "args" => (Ty::List(E::Text), "args_list()".into()),
                "files" => (Ty::List(E::Text), format!("files_in({r}{}, {})", self.txt(one(&mut a))?, self.ln)),
                "quit" if a.len() > 1 => return self.e("`quit` takes at most one number: 0 when all went well, 1 when something went wrong.", "like: quit()   or   quit(1)"),
                "quit" => {
                    let code = if a.is_empty() { "0".to_string() } else { format!("({}) as i32", self.num(one(&mut a))?) };
                    (Ty::Unit, if self.js { "quit()".into() } else if self.keeping() { format!("{{ let code = {}; keep(g); flush_out(); std::process::exit(code) }}", code) } else { format!("{{ let code = {}; flush_out(); std::process::exit(code) }}", code) })
                }
                // fail("no order 7", "missing")     and later   if problem_kind() = "missing"
                "fail" if a.len() == 2 => {
                    let said = self.txt(one(&mut a))?;
                    let kind = one(&mut a);
                    let kind = if kind.0 == Ty::Num { if self.js { format!("String({})", kind.1) } else { format!("format!(\"{{}}\", {})", kind.1) } } else { self.txt(kind)? };
                    // the same problem going on to whoever called this keeps the line where it happened
                    let same = kind.contains("lw_kind") || kind.contains("problem_kind(");
                    (Ty::Unit, format!("fail_as({}, {}, {})", said, kind, if same { 0 } else { self.ln }))
                }
                "problem_kind" => {
                    let p = self.ex(&Expr::Var("problem".into())).ok().flatten().map(|p| p.1).ok_or_else(|| dg(self.ln, "Nothing has gone wrong yet here, so there's no kind of problem.", "use it after  if it fails").hl("problem_kind"))?;
                    (Ty::Text, format!("problem_kind({r}{})", p))
                }
                "fail" if a.len() > 2 || a.is_empty() => return self.e("`fail` takes the words to show, and a kind if you like.", "like: fail(\"no order 7\", \"missing\")"),
                "fail" => (Ty::Unit, format!("die({}, {}, {:?})", self.ln, self.txt(one(&mut a))?, "")),
                "changed" => {
                    let v = self.txt(one(&mut a))?;
                    let id = one(&mut a).1;
                    (Ty::Bool, format!("lw_changed({}, {})", id, v))
                }
                "seed" => (Ty::Unit, format!("seed({})", self.num(one(&mut a))?)),
                "lw_show" => {
                    let v = self.txt(one(&mut a))?;
                    (Ty::Text, format!("lw_show({r}{}, {r}{})", v, self.txt(one(&mut a))?))
                }
                "lw_pull" => {
                    let l = one(&mut a);
                    let at = self.num(one(&mut a))?;
                    match l.0 {
                        Ty::List(E::Unknown) => return Ok(None),
                        Ty::List(e) => (elem(e), format!("lw_pull({r}{}, {}, {})", l.1, at, self.ln)),
                        t => return self.e(format!("This needs a list, but got {}.", tname(t)), "make one first, like: names = [\"Sam\", \"Jo\"]"),
                    }
                }
                "lw_put" => {
                    let l = one(&mut a);
                    let at = self.num(one(&mut a))?;
                    let v = one(&mut a);
                    match l.0 {
                        Ty::List(E::Unknown) => return Ok(None),
                        Ty::List(e) if to_elem(v.0) == Some(e) => (Ty::Unit, format!("lw_put({r}{}, {}, {})", l.1, at, v.1)),
                        t => return self.e(format!("{} can't go in {}.", tname(v.0), tname(t)), "a list holds one kind of thing."),
                    }
                }
                "lw_pipe_put" => {
                    let n = self.txt(one(&mut a))?;
                    (Ty::Unit, format!("lw_pipe_put({r}{}, {r}{})", n, self.txt(one(&mut a))?))
                }
                "lw_pipe_next" => (Ty::Text, format!("lw_pipe_next({r}{})", self.txt(one(&mut a))?)),
                "lw_pipe_size" => (Ty::Num, format!("lw_pipe_size({r}{})", self.txt(one(&mut a))?)),
                "read_bytes" => (Ty::List(E::Num), format!("read_bytes({r}{}, {})", self.txt(one(&mut a))?, self.ln)),
                "save_bytes" => {
                    let f = self.txt(one(&mut a))?;
                    let l = one(&mut a);
                    if merge(l.0, Ty::List(E::Num)).is_none() {
                        return self.e("`save_bytes` needs a list of numbers.", "like: save_bytes(\"new.bin\", [72, 105])");
                    }
                    (Ty::Unit, format!("save_bytes({r}{}, {r}{}, {})", f, l.1, self.ln))
                }
                "is_folder" => (Ty::Bool, format!("is_folder({r}{})", self.txt(one(&mut a))?)),
                "make_folder" | "delete_file" | "delete_folder" => (Ty::Unit, format!("{}({r}{}, {})", n, self.txt(one(&mut a))?, self.ln)),
                "move_file" => {
                    let f = self.txt(one(&mut a))?;
                    (Ty::Unit, format!("move_file({r}{}, {r}{}, {})", f, self.txt(one(&mut a))?, self.ln))
                }
                "file_age" => (Ty::Num, format!("file_age({r}{}, {})", self.txt(one(&mut a))?, self.ln)),
                "computer" => (Ty::Text, format!("computer({r}{}, {})", self.txt(one(&mut a))?, self.ln)),
                "call_library" => {
                    if a.len() < 2 {
                        return self.e("`call_library` needs a file and the name of what to run in it.", "like: call_library(\"user32.dll\", \"GetSystemMetrics\", 0)");
                    }
                    let (l, f) = (self.txt(one(&mut a))?, self.txt(one(&mut a))?);
                    let mut v = Vec::new();
                    while !a.is_empty() {
                        let x = one(&mut a);
                        v.push(if x.0 == Ty::Text { format!("LibArg::T({})", x.1) } else { format!("LibArg::N({})", if x.0 == Ty::Bool { format!("(({}) as i32 as f64)", x.1) } else { self.num(x)? }) });
                    }
                    (Ty::Num, format!("call_library({r}{}, {r}{}, vec![{}], {})", l, f, v.join(", "), self.ln))
                }
                "exists" => (Ty::Bool, format!("file_exists({r}{})", self.txt(one(&mut a))?)),
                "command" => (Ty::Text, format!("{{ let c = {}; let away = Away::go(true); let r = run_program(&c, {}); away.back(g); r }}", self.txt(one(&mut a))?, self.ln)),
                "try_command" => {
                    if a.is_empty() || a.len() > 4 {
                        return self.e("`try_command` takes the command, and if you like what to type into it, the folder to run it in and the most seconds it may take.", "like: try_command(\"git push\")   or   try_command(\"sort\", names, \"\", 60)");
                    }
                    let c = self.txt(one(&mut a))?;
                    let give = if a.is_empty() { "String::new()".to_string() } else { self.txt(one(&mut a))? };
                    let at = if a.is_empty() { "String::new()".to_string() } else { self.txt(one(&mut a))? };
                    let most = if a.is_empty() { "0.0".to_string() } else { self.num(one(&mut a))? };
                    (Ty::Text, format!("{{ let c = {}; let i: String = {}; let f: String = {}; let s: f64 = {}; let away = Away::go(true); let r = try_command(&c, &i, &f, s, {}); away.back(g); r }}", c, give, at, most, self.ln))
                }
                "command_worked" => (Ty::Bool, "command_worked()".into()),
                "command_mistake" => (Ty::Text, "command_mistake()".into()),
                "answer_code" => (Ty::Num, "answer_code()".into()),
                "answer_header" => (Ty::Text, format!("answer_header({r}{})", self.txt(one(&mut a))?)),
                "serve" => {
                    if a.is_empty() || a.len() > 2 {
                        return self.e("`serve` needs a port number.", "like: serve 8080   or, so your whole network can use it:  serve 8080 everyone");
                    }
                    let p = self.num(one(&mut a))?;
                    let who = if a.is_empty() { "String::new()".to_string() } else { self.txt(one(&mut a))? };
                    (Ty::Unit, if self.js { "await api_serve()".to_string() } else { format!("{{ let p = {}; let w = {}; api_serve(g, p, &w, {}) }}", p, who, self.ln) })
                }
                "share" => {
                    if a.is_empty() || a.len() > 3 {
                        return self.e("`share` needs the name of a folder or a file.", "like: share \"public\"   or, to give its files an address of their own:  share(\"photos\", \"/photos\")   and to leave some out:  share(\"photos\", \"/photos\", \"*.psd, private\")");
                    }
                    let f = self.txt(one(&mut a))?;
                    let none = if self.js { "\"\"" } else { "String::new()" };
                    let at = if a.is_empty() { none.to_string() } else { self.txt(one(&mut a))? };
                    let not = if a.is_empty() { none.to_string() } else { self.txt(one(&mut a))? };
                    (Ty::Unit, format!("api_share({r}{}, {r}{}, {r}{}, {})", f, at, not, self.ln))
                }
                "refuse" => {
                    let c = self.num(one(&mut a))?;
                    let m = self.txt(one(&mut a))?;
                    (Ty::Unit, if self.js { format!("refuse({}, {}, {})", c, m, self.ln) } else { format!("{{ let c = {}; let m = {}; refuse(c, m, {}); }}", c, m, self.ln) })
                }
                "header" => (Ty::Text, format!("web_header({r}{})", self.txt(one(&mut a))?)),
                "html" => (Ty::Text, format!("as_html({})", self.txt(one(&mut a))?)),
                "is_picture" => (Ty::Bool, format!("is_photo({r}{})", self.txt(one(&mut a))?)),
                "as_picture" => (Ty::Text, format!("as_photo({}, {})", self.txt(one(&mut a))?, self.ln)),
                "cookie" => (Ty::Text, format!("web_cookie({r}{})", self.txt(one(&mut a))?)),
                "give_cookie" => {
                    let (c, v, d) = (self.txt(one(&mut a))?, self.txt(one(&mut a))?, self.num(one(&mut a))?);
                    (Ty::Unit, if self.js { format!("api_cookie({}, {}, {}, {})", c, v, d, self.ln) } else { format!("{{ let c = {}; let v = {}; let d = {}; api_cookie(&c, &v, d, {}) }}", c, v, d, self.ln) })
                }
                "limit" => {
                    if a.len() < 2 || a.len() > 3 {
                        return self.e("`limit` needs how many times, and in how many seconds.", "like: limit 5, 60   which is 5 times a minute for each visitor");
                    }
                    let (n, s) = (self.num(one(&mut a))?, self.num(one(&mut a))?);
                    if self.js {
                        let w = if a.is_empty() { "null".to_string() } else { self.txt(one(&mut a))? };
                        return Ok(Some((Ty::Unit, format!("api_limit({}, {}, {}, {})", n, s, w, self.ln))));
                    }
                    let w = if a.is_empty() { "None".to_string() } else { format!("Some({})", self.txt(one(&mut a))?) };
                    (Ty::Unit, format!("{{ let n = {}; let s = {}; let w = {}; api_limit(g, n, s, w, {}) }}", n, s, w, self.ln))
                }
                "visit" => {
                    if a.is_empty() || a.len() > 3 {
                        return self.e("`visit` needs an address from this program.", "like: visit(\"/hello/Sam\")   or   visit(\"POST /players\", data)");
                    }
                    let u = self.txt(one(&mut a))?;
                    let heads = if a.len() < 2 { None } else { a.pop() };
                    if heads.as_ref().map_or(false, |h| !matches!(h.0, Ty::Dict(E::Text | E::Unknown))) {
                        return self.e("The last part of `visit` is a dictionary of text: the headers that go along.", "like: dictionary(\"Authorization\", \"Bearer \" + key)");
                    }
                    if self.js {
                        let d = if a.is_empty() { "null".to_string() } else { format!("tojson({})", one(&mut a).1) };
                        return Ok(Some((Ty::Text, format!("(await api_visit({}, {}, {}, {}))", u, d, self.ln, heads.map_or("null".into(), |h| h.1)))));
                    }
                    let d = if a.is_empty() { "None".to_string() } else { format!("Some(({}).js())", one(&mut a).1) };
                    (Ty::Text, format!("{{ let u = {}; let d = {}; {} api_visit(g, &u, d, h, {}) }}", u, d, heads.map_or("let h = vec![];".into(), |h| format!("let h: Dct<String> = {}; let h: Vec<(String, String)> = h.borrow().0.iter().map(|p| (p.0.to_string(), p.1.clone())).collect();", h.1)), self.ln))
                }
                "number" => (Ty::Num, self.num(one(&mut a))?),
                "text" => (Ty::Text, self.txt(one(&mut a))?),
                "random" => {
                    let x = self.num(one(&mut a))?;
                    let y = self.num(one(&mut a))?;
                    (Ty::Num, format!("rnd({}, {})", x, y))
                }
                "round" if a.len() == 2 => {
                    let x = self.num(one(&mut a))?;
                    (Ty::Num, format!("round_to({}, {})", x, self.num(one(&mut a))?))
                }
                "today" => (Ty::Text, "today_txt()".into()),
                "timenow" => (Ty::Text, "time_txt()".into()),
                "say" => (Ty::Unit, format!("speak({})", self.txt(one(&mut a))?)),
                "secret" => (Ty::Text, format!("secret({}, {})", self.num(one(&mut a))?, self.ln)),
                "hash" => (Ty::Text, format!("sha256(&{})", self.txt(one(&mut a))?)),
                "seal" => {
                    let (m, k) = (self.txt(one(&mut a))?, self.txt(one(&mut a))?);
                    (Ty::Text, format!("{{ let m = {}; let k = {}; sign_txt(&m, &k, {}) }}", m, k, self.ln))
                }
                "sealed" => {
                    let (m, k, s) = (self.txt(one(&mut a))?, self.txt(one(&mut a))?, self.txt(one(&mut a))?);
                    (Ty::Bool, format!("{{ let m = {}; let k = {}; let s = {}; signed_ok(&m, &k, &s, {}) }}", m, k, s, self.ln))
                }
                "lock" if self.js => (Ty::Text, format!("(await lock_pass({}, {}))", self.txt(one(&mut a))?, self.ln)),
                "lock" => (Ty::Text, format!("lock_pass(&{}, {})", self.txt(one(&mut a))?, self.ln)),
                "stretch" => {
                    let (p, s) = (self.txt(one(&mut a))?, self.txt(one(&mut a))?);
                    (Ty::Text, if self.js { format!("(await stretch({}, {}, {}))", p, s, self.ln) } else { format!("{{ let p = {}; let s = {}; slow_rounds(&p, &s, 6) }}", p, s) })
                }
                "human" => {
                    let t = self.txt(one(&mut a))?;
                    (Ty::Bool, if self.js { format!("(await is_human({}, {}))", t, self.ln) } else { format!("{{ let t = {}; let away = Away::go(true); let r = is_human(&t, {}); away.back(g); r }}", t, self.ln) })
                }
                "send_email" => {
                    let (t, s, m) = (self.txt(one(&mut a))?, self.txt(one(&mut a))?, self.txt(one(&mut a))?);
                    (Ty::Unit, if self.js { format!("send_mail({}, {}, {}, {})", t, s, m, self.ln) } else { format!("{{ let t = {}; let s = {}; let m = {}; let away = Away::go(true); send_mail(&t, &s, &m, {}); away.back(g); }}", t, s, m, self.ln) })
                }
                "unlocks" => {
                    let (p, l) = (self.txt(one(&mut a))?, self.txt(one(&mut a))?);
                    (Ty::Bool, if self.js { format!("(await unlocks({}, {}))", p, l) } else { format!("{{ let p = {}; let l = {}; unlocks(&p, &l) }}", p, l) })
                }
                "round" | "sqrt" | "abs" | "floor" => (Ty::Num, format!("({}).{}()", self.num(one(&mut a))?, n)),
                "sin" | "cos" => (Ty::Num, format!("({}).to_radians().{}()", self.num(one(&mut a))?, n)),
                "camera" | "spin" | "light" | "fog" => {
                    let mut ns = Vec::new();
                    while !a.is_empty() {
                        ns.push(self.num(one(&mut a))?);
                    }
                    (Ty::Unit, format!("w_{}({}, {})", n, ns.join(", "), self.ln))
                }
                "dictionary" => {
                    if a.len() % 2 == 1 {
                        return self.e("A dictionary needs pairs: a key, then its value.", "like: dictionary(\"Sam\", 16, \"Alex\", 15)");
                    }
                    let mut pairs = Vec::new();
                    let mut kept: Vec<(Ty, String)> = Vec::new();
                    let mut e = E::Unknown;
                    let mut rec: Option<Vec<String>> = args.iter().step_by(2).map(|k| match k {
                        Expr::Str(s) if s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => Some(s.clone()),
                        _ => None,
                    }).collect();
                    if let Some(r) = &rec {
                        if (0..r.len()).any(|i| r[..i].iter().any(|x| x.eq_ignore_ascii_case(&r[i]))) {
                            rec = None;
                        }
                    }
                    while !a.is_empty() {
                        let k = one(&mut a);
                        let v = one(&mut a);
                        if k.0 != Ty::Text {
                            return self.e(format!("Dictionary keys must be text, but this one is {}.", tname(k.0)), "put the key in quotes, like: dictionary(\"Sam\", 16)");
                        }
                        let Some(ve) = to_elem(v.0) else {
                            return self.e(format!("A dictionary can hold numbers, text, true/false, things or lists, but not {}.", tname(v.0)), "put simple values in it.");
                        };
                        e = match merge_e(e, ve) {
                            Some(m) => m,
                            // {name: "Sam", age: 16}  is one thing with parts of its own
                            None if rec.is_some() => {
                                let mut vals = std::mem::take(&mut kept);
                                vals.push(v);
                                while !a.is_empty() {
                                    one(&mut a);
                                    vals.push(one(&mut a));
                                }
                                if let Some(bad) = vals.iter().find(|v| to_elem(v.0).is_none()) {
                                    let t = tname(bad.0);
                                    return self.e(format!("A dictionary can hold numbers, text, true/false, things or lists, but not {}.", t), "put simple values in it.");
                                }
                                let kinds: Vec<Ty> = vals.iter().map(|v| v.0).collect();
                                let i = self.mixed_kind(&kinds, rec.take())?;
                                return self.make_thing(i, vals.into_iter().map(Some).collect());
                            }
                            None => return self.e("A dictionary holds one kind of value, but this one mixes them.", "make the values all numbers, or all text."),
                        };
                        kept.push(v.clone());
                        pairs.push((k.1, v.1));
                    }
                    let code = if self.js {
                        format!("new Map([{}])", pairs.iter().map(|(k, v)| format!("[{}, {}]", k, v)).collect::<Vec<_>>().join(", "))
                    } else {
                        format!("newdct(vec![{}])", pairs.iter().map(|(k, v)| format!("({}, {})", k, v)).collect::<Vec<_>>().join(", "))
                    };
                    (Ty::Dict(e), code)
                }
                "keys" => {
                    let v = one(&mut a);
                    match v.0 {
                        Ty::Dict(_) => (Ty::List(E::Text), format!("dkeys({r}{})", v.1)),
                        // loop place, name in names
                        Ty::List(_) => (Ty::List(E::Num), format!("lplaces({r}{})", v.1)),
                        Ty::Text => (Ty::List(E::Text), format!("jkeys({r}{}, {})", v.1, self.ln)),
                        t => return self.e(format!("`keys` gives the keys of a dictionary, but this is {}.", tname(t)), "like: keys(ages)"),
                    }
                }
                "part" => {
                    let v = one(&mut a);
                    let x = self.num(one(&mut a))?;
                    let y = self.num(one(&mut a))?;
                    match v.0 {
                        Ty::List(e) => (Ty::List(e), format!("lpart({r}{}, {}, {})", v.1, x, y)),
                        Ty::Text => (Ty::Text, format!("tpart({}, {}, {})", if self.js { v.1 } else { lent(&v.1, &[&x, &y]) }, x, y)),
                        t => return self.e(format!("`part` cuts a piece out of text or a list, but this is {}.", tname(t)), "like: part(\"hello\", 1, 4)   gives  ell"),
                    }
                }
                "sort" | "reverse" => {
                    let v = one(&mut a);
                    match v.0 {
                        Ty::Text if n == "reverse" => (Ty::Text, format!("treverse({r}{})", v.1)),
                        Ty::List(E::Thing(_)) if n == "sort" => return self.e("A list of things can't be sorted like this: Lakerek can't tell which thing comes first.", "say what to sort by, like:  sort players by item.score"),
                        Ty::List(E::Of(_)) if n == "sort" => return self.e("A list of lists can't be sorted like this: Lakerek can't tell which one comes first.", "say what to sort by, like:  sort rows by item[1]   or   sort words by length(item)"),
                        Ty::List(_) => (Ty::Unit, format!("l{}({r}{})", n, v.1)),
                        t => return self.e(format!("`{}` works on a list, but this is {}.", n, tname(t)), format!("like: {}(names)", n)),
                    }
                }
                "join" => {
                    let v = one(&mut a);
                    let sep = self.txt(one(&mut a))?;
                    if let (Ty::Thing(i), true) = (v.0, self.is_row(v.0)) {
                        let n = self.things[i as usize].1.len();
                        let all: Vec<String> = (1..=n).map(|k| if self.js { format!("show1(r.f_{})", k) } else { format!("r.f_{}.show()", k) }).collect();
                        return Ok(Some((Ty::Text, if self.js { format!("((r) => [{}].join({}))({})", all.join(", "), sep, v.1) } else { format!("{{ let o = {}; let r = o.get({}); let t = [{}].join(&*({})); t }}", v.1, self.ln, all.join(", "), sep) })));
                    }
                    match v.0 {
                        Ty::List(_) => (Ty::Text, format!("ljoin({r}{}, {r}{})", v.1, sep)),
                        t => return self.e(format!("`join` sticks the things in a list together, but this is {}.", tname(t)), "like: join(names, \", \")"),
                    }
                }
                "length" => {
                    let v = one(&mut a);
                    if v.0 == Ty::Dict(E::Unknown) && v.1.starts_with("newdct(") {
                        (Ty::Num, "0.0_f64".to_string())
                    } else if let Ty::Dict(_) = v.0 {
                        (Ty::Num, format!("dlen(&{})", v.1))
                    } else if let (Ty::Thing(i), true) = (v.0, self.is_row(v.0)) {
                        (Ty::Num, format!("{}.0", self.things[i as usize].1.len()))
                    } else if let Ty::Thing(_) = v.0 {
                        return self.e("A thing doesn't have a length.", "use one of its parts, like: length(p.name)");
                    } else if v.0 == Ty::List(E::Unknown) && v.1.starts_with("newlst(") {
                        (Ty::Num, "0.0_f64".to_string())
                    } else if matches!(v.0, Ty::List(_)) {
                        (Ty::Num, format!("llen(&({}))", v.1))
                    } else {
                        (Ty::Num, format!("tlen({})", lent(&self.txt(v)?, &[])))
                    }
                }
                "wait" => {
                    let n = self.num(one(&mut a))?;
                    let n = if self.keeping() { format!("{{ let s = {}; keep_wait(g, s) }}", n) } else { n };
                    (Ty::Unit, if self.tasks { format!("{{ let s = {}; let away = Away::go(false); wait(s); away.back(g); }}", n) } else { format!("wait({})", n) })
                }
                "list" => {
                    let mut e = E::Unknown;
                    for v in &a {
                        let Some(ve) = to_elem(v.0) else {
                            return self.e(format!("A list can hold numbers, text, true/false, things or lists, but not {}.", tname(v.0)), "put simple values in it, like: list(1, 2, 3)");
                        };
                        e = match merge_e(e, ve) {
                            Some(m) => m,
                            None if ve == E::No || e == E::No => return Err(self.no_way(if e == E::No { v.0 } else { elem(e) })),
                            // [invoice, subscription]  when both are payable
                            None if self.faces.iter().any(|f| a.iter().all(|v| matches!(v.0, Ty::Thing(i) if f.0 == i as usize || f.1.contains(&(i as usize))))) => {
                                let w = self.faces.iter().find(|f| a.iter().all(|v| matches!(v.0, Ty::Thing(i) if f.0 == i as usize || f.1.contains(&(i as usize))))).unwrap().0;
                                a = a.into_iter().map(|v| self.as_face(Ty::Thing(w as _), v)).collect();
                                e = E::Thing(w as _);
                                break;
                            }
                            // ["Mug", 2, 350]  is a row: each place has its own kind, and row[1] is the text
                            None if a.len() <= 24 && a.iter().all(|v| to_elem(v.0).is_some() && !matches!(v.0, Ty::No | Ty::Py)) => {
                                let kinds: Vec<Ty> = a.iter().map(|v| v.0).collect();
                                let i = self.row_kind(&kinds)?;
                                return self.make_thing(i, a.into_iter().map(Some).collect());
                            }
                            None => return self.e("A list holds one kind of thing, but this one mixes them.", "make them all numbers, or all text. To keep a name and a number together, make a thing, like: thing item has name, price"),
                        };
                    }
                    let codes: Vec<String> = a.into_iter().map(|v| v.1).collect();
                    (Ty::List(e), if self.js { format!("[{}]", codes.join(", ")) } else if codes.is_empty() { "newlst(Vec::new())".to_string() } else { format!("newlst(vec![{}])", codes.join(", ")) })
                }
                "pick" => {
                    let v = one(&mut a);
                    match v.0 {
                        Ty::List(E::Unknown) if !self.fin => return Ok(None),
                        Ty::List(E::Unknown) => return self.e("Nothing is ever put in this list, so there's nothing to pick.", "add things first, like: add \"Sam\" to names"),
                        Ty::List(e) => (elem(e), format!("lpick({r}{}, {})", v.1, self.ln)),
                        t => return self.e(format!("`pick` chooses from a list, but this is {}.", tname(t)), "like: pick(names)"),
                    }
                }
                "save" => {
                    let f = self.txt(one(&mut a))?;
                    let v = self.txt(one(&mut a))?;
                    (Ty::Unit, format!("fsave({r}{}, {r}{}, {})", f, v, self.ln))
                }
                "load" => (Ty::Text, format!("fload({r}{})", self.txt(one(&mut a))?)),
                "clear" => (Ty::Unit, if self.uses_win { "w_clear()".into() } else { "term_clear()".into() }),
                "beep" => (Ty::Unit, "beep()".into()),
                "effect" => {
                    if let Some(Expr::Str(s)) = args.first() {
                        let low = s.trim().to_lowercase();
                        if !EFFECTS.contains(&low.as_str()) {
                            let d = dg(self.ln, format!("There's no sound called \"{}\".", s), format!("use one of: {}", EFFECTS.join(", "))).hl(s);
                            return Err(match suggest(&low, EFFECTS.iter().copied()) {
                                Some(w) => d.swap(&w),
                                None => d,
                            });
                        }
                    }
                    (Ty::Unit, format!("effect({}, {})", self.txt(one(&mut a))?, self.ln))
                }
                "sound" => {
                    let f = self.num(one(&mut a))?;
                    let d = self.num(one(&mut a))?;
                    (Ty::Unit, format!("sound({}, {})", f, d))
                }
                "red" | "green" | "yellow" | "blue" | "purple" | "cyan" => {
                    let code = match n { "red" => "91", "green" => "92", "yellow" => "93", "blue" => "94", "purple" => "95", _ => "96" };
                    (Ty::Text, format!("colour({:?}, {})", code, self.txt(one(&mut a))?))
                }
                "window" => {
                    let w = self.num(one(&mut a))?;
                    let h = self.num(one(&mut a))?;
                    let t = if a.is_empty() { if self.js { "\"Lakerek\"" } else { "String::from(\"Lakerek\")" }.to_string() } else { self.txt(one(&mut a))? };
                    (Ty::Unit, format!("w_window({}, {}, {}, {})", w, h, t, self.ln))
                }
                "color" => (Ty::Unit, format!("w_color({}, {})", self.txt(one(&mut a))?, self.ln)),
                "circle" | "box" | "line" | "write" | "cube" | "ball" | "block" | "cone" | "tube" | "sparks" | "triangle" => {
                    let need = shape_arity(n).unwrap();
                    let colour = if a.len() > need { Some(self.txt(a.pop().unwrap())?) } else { None };
                    let mut ns = Vec::new();
                    while !a.is_empty() {
                        let v = one(&mut a);
                        ns.push(if n == "write" && a.is_empty() { self.txt(v)? } else { self.num(v)? });
                    }
                    let draw = format!("w_{}({}, {})", n, ns.join(", "), self.ln);
                    (Ty::Unit, match colour {
                        Some(c) => format!("{{ w_color({}, {}); {} }}", c, self.ln, draw),
                        None => draw,
                    })
                }
                "show" => {
                    self.saw_show = true;
                    (Ty::Unit, self.keeps("keep_soon(g)", format!("w_show({})", self.ln)))
                }
                "key" | "pressed" => (Ty::Bool, format!("w_key({}, {})", self.txt(one(&mut a))?, self.ln)),
                "mousex" | "mousey" => (Ty::Num, format!("w_{}({})", n, self.ln)),
                "click" => (Ty::Bool, format!("w_click({})", self.ln)),
                "camera_follow" => {
                    let x = self.num(one(&mut a))?;
                    let y = self.num(one(&mut a))?;
                    (Ty::Unit, format!("w_follow({}, {}, {})", x, y, self.ln))
                }
                "camera_off" => (Ty::Unit, "w_follow_off()".into()),
                "rightclick" => (Ty::Bool, format!("w_rclick({})", self.ln)),
                "now" => (Ty::Text, "now_txt()".into()),
                "append" => {
                    if let Ty::List(_) | Ty::Dict(_) = a[0].0 {
                        return Err(dg(self.ln, "`append` adds a line to a file, not something to a list.", "write `add` for lists, like: add \"Sam\" to names").hl("append"));
                    }
                    let f = self.txt(one(&mut a))?;
                    let t = self.txt(one(&mut a))?;
                    (Ty::Unit, format!("fappend({r}{}, {r}{}, {})", f, t, self.ln))
                }
                "readlines" => (Ty::List(E::Text), format!("freadlines({r}{})", self.txt(one(&mut a))?)),
                "split" => {
                    let x = self.txt(one(&mut a))?;
                    let y = self.txt(one(&mut a))?;
                    (Ty::List(E::Text), format!("tsplit({r}{}, {r}{})", x, y))
                }
                "replace" => {
                    let x = self.txt(one(&mut a))?;
                    let y = self.txt(one(&mut a))?;
                    let z = self.txt(one(&mut a))?;
                    (Ty::Text, format!("treplace({r}{}, {r}{}, {r}{})", x, y, z))
                }
                "safe" => (Ty::Text, format!("tsafe({r}{})", self.txt(one(&mut a))?)),
                "isnumber" => (Ty::Bool, format!("isnum({r}{})", self.txt(one(&mut a))?)),
                "listen" => (Ty::Unit, format!("web_listen({}, {})", self.num(one(&mut a))?, self.ln)),
                "visitor" => (Ty::Text, if self.tasks { format!("{{ let away = Away::go(false); let r = web_next({}); away.back(g); r }}", self.ln) } else { format!("web_next({})", self.ln) }),
                "method" => (Ty::Text, format!("web_method({})", self.ln)),
                "posted" => (Ty::Text, format!("web_posted({r}{}, {})", self.txt(one(&mut a))?, self.ln)),
                "reply" => (Ty::Unit, format!("web_reply_text({}, {})", self.txt(one(&mut a))?, self.ln)),
                "reply_file" => (Ty::Unit, format!("web_reply_file(&{}, {})", self.txt(one(&mut a))?, self.ln)),
                "notfound" => (Ty::Unit, format!("web_notfound({})", self.ln)),
                _ => {
                    let how = one_builtin(n).map_or("", |b| b.2);
                    return self.e(format!("`{}` can't be used like this.", n), format!("write it like: {}", how));
                }
            }));
        }
        let r = self.call_user(n, vals)?;
        self.settle_args(n, args, &kinds, 0)?;
        Ok(r)
    }
    fn settle_args(&mut self, n: &str, args: &[Expr], kinds: &[Option<Ty>], skip: usize) -> R<()> {
        let want: Vec<Option<Ty>> = match self.things.iter().position(|t| t.0 == n) {
            Some(ti) => self.tf[ti].clone(),
            None => self.fp[n].clone(),
        };
        for (i, (a, k)) in args.iter().zip(kinds).enumerate() {
            if let (Some(k), Some(Some(w))) = (k, want.get(i + skip)) {
                self.settle(a, *k, *w)?;
            }
        }
        Ok(())
    }

    // which version of a function to call: c_ checks what it needs first, p_ is a copy for proven code
    fn fname(&self, n: &str) -> String {
        let kind = if self.contracts.contains(n) { if self.trust { "f" } else { "c" } } else if self.trust && self.helpers.contains(n) { "p" } else { "f" };
        format!("{}_{}", kind, rid(n))
    }

    // a function the user made (or a new thing), with its inputs already worked out
    fn call_user(&mut self, n: &str, vals: Vec<V>) -> R<V> {
        if let Some(ti) = self.things.iter().position(|t| t.0 == n) {
            return self.make_thing(ti, vals);
        }
        let pnames = self.fnames[n].clone();
        let mut code = String::from("{ ");
        let mut js_args: Vec<String> = Vec::new();
        let mut known = true;
        for (i, v) in vals.into_iter().enumerate() {
            match v {
                None => known = false,
                Some(v) => {
                    let (t, c) = match self.fp[n][i] { Some(w) if !self.faces.is_empty() => self.as_face(w, v), _ => v };
                    match self.fp[n][i] {
                        None => {
                            self.fp.get_mut(n).unwrap()[i] = Some(t);
                            if self.cur.as_deref() == Some(n) {
                                self.params[i].1 = Some(t);
                            }
                            self.changed = true;
                        }
                        Some(pt) if merge(pt, t).is_none() && self.said.contains(n) && kinds::says_kind(n, &pnames[i]) => {
                            let short = n.split('.').last().unwrap_or(n);
                            return Err(dg(self.ln, format!("`{}` wants {} for `{}`, but here it gets {}.", short, self.kind_name(pt), pnames[i], self.kind_name(t)), match (pt, t) {
                                (Ty::Num, Ty::Text) => "to turn text into a number, write:  number(...)".to_string(),
                                (Ty::Text, _) => "to turn it into text, write:  text(...)".to_string(),
                                (Ty::List(_), Ty::List(_)) if !self.faces.is_empty() => format!("make the list with its kind, like:  all as list of {} = []", self.kind_name(pt).trim_start_matches("a list of ")),
                                _ => format!("give it {}.", self.kind_name(pt)),
                            }).hl(short));
                        }
                        Some(pt) if merge(pt, t).is_none() => {
                            return Err(dg(
                                self.ln,
                                format!("`{}` was given {} for `{}` before, but here it gets {}. An input always takes the same kind of value.", n, tname(pt), pnames[i], tname(t)),
                                format!("give `{}` {} here too.", n, tname(pt)),
                            )
                            .hl(n))
                        }
                        // first only an empty list, now a list of something
                        Some(pt) if merge(pt, t) != Some(pt) => {
                            let m = merge(pt, t);
                            self.fp.get_mut(n).unwrap()[i] = m;
                            if self.cur.as_deref() == Some(n) {
                                self.params[i].1 = m;
                            }
                            self.changed = true;
                        }
                        _ => {}
                    }
                    if t == Ty::No && self.fin && self.fp[n][i] == Some(Ty::No) {
                        if pnames[i].starts_with("lw_") || pnames[i].starts_with("lt_") {
                            return Err(dg(self.ln, format!("`{}` can't work with `nothing` here. `nothing` only goes where a thing goes.", n), "give it a value of the kind you want back, like 0 or \"\".").hl("nothing"));
                        }
                        return Err(dg(self.ln, format!("`{}` is only ever given `nothing` for `{}`, so I can't tell what it's for.", n, pnames[i]), "give it a thing somewhere, or take that input out.").hl("nothing"));
                    }
                    js_args.push(c.clone());
                    code.push_str(&format!("let a{} = {}; ", i, c));
                }
            }
        }
        let call_args: Vec<String> = (0..pnames.len()).map(|i| format!(", a{}", i)).collect();
        code.push_str(&format!("let _c = Cs::at(g, {}); {}(g{}) }}", self.ln, self.fname(n), call_args.concat()));
        if self.js {
            code = if self.tasks { format!("({}{}({}))", JS_CALL, self.fname(n), js_args.join(", ")) } else { format!("($cs.push({}), $csPop({}{}({})))", self.ln, JS_CALL, self.fname(n), js_args.join(", ")) };
        }
        if !known {
            return Ok(None);
        }
        Ok(self.fr[n].map(|t| (t, code)))
    }

    // p.health  (reading a part of a thing)
    fn field(&mut self, i: usize, oc: String, name: &str, called: bool) -> R<V> {
        let name = name.to_lowercase();
        let (tn, parts) = self.things[i].clone();
        let Some(k) = parts.iter().position(|p| p.eq_ignore_ascii_case(&name)) else {
            if self.is_rec(Ty::Thing(i as _)) {
                return Err(dg(self.ln, format!("There's no `{}` in this dictionary. It has: {}", name, parts.join(", ")), format!("put it in from the start, like: {{{}: ..., {}: ...}}", parts[0], name)).hl(&name));
            }
            if called {
                return Err(dg(self.ln, format!("`{}` has no function called `{}`.", tn, name), format!("make one, like:  function {}.{} =", tn, name)).hl(&name));
            }
            let d = dg(self.ln, format!("`{}` has no part called `{}`. Its parts are: {}", tn, name, parts.join(", ")), "").hl(&name);
            return Err(match suggest(&name, parts.iter().map(|s| s.as_str())) {
                Some(s) => Diag { fix: format!("did you mean `{}`?", s), ..d }.swap(&s),
                None => Diag { fix: format!("add it to the line  thing {} has ...", tn), ..d },
            });
        };
        if called {
            return Err(dg(self.ln, format!("`{}` is a part of a thing, not a function.", name), format!("leave out the ( ), like: p.{}", name)).hl(&name));
        }
        let name = parts[k].clone();
        let Some(t) = self.tf[i][k].filter(|t| self.fin || *t != Ty::No) else {
            if self.fin {
                return Err(dg(self.ln, format!("I couldn't work out what `{}` holds.", name), format!("make a {} somewhere, like: p = {}(...)", tn, tn)).hl(&name));
            }
            return Ok(None);
        };
        let ln = self.ln;
        Ok(Some((t, if self.js { format!("thf({}, {}).f_{}", oc, ln, rid(&name)) } else { format!("{{ let o = {}; let v = o.get({}).f_{}.clone(); v }}", oc, ln, rid(&name)) })))
    }
    // player("Sam", 100)  (making a new thing)
    // the kind of thing that a row like  ["Mug", 2, 350]  is
    fn row_kind(&mut self, kinds: &[Ty]) -> R<usize> {
        self.mixed_kind(kinds, None)
    }
    fn mixed_kind(&mut self, kinds: &[Ty], keys: Option<Vec<String>>) -> R<usize> {
        // one more of a kind that's already here, like the next line in a list of them
        let start = keys.as_ref().map_or(format!("row__{}_", kinds.len()), |k| format!("rec__{}__", k.join("__")));
        let mut n = 0;
        for i in 0..self.things.len() {
            if !self.things[i].0.starts_with(&start) || self.things[i].1.len() != kinds.len() {
                continue;
            }
            n += 1;
            let now: Option<Vec<Ty>> = self.tf[i].iter().zip(kinds).map(|(t, k)| t.map_or(Some(*k), |t| merge(t, *k))).collect();
            if now.is_some() {
                return Ok(i);
            }
        }
        let name = format!("{}{}", start, n + 1);
        if self.things.len() > 240 {
            return self.e("That's too many kinds of lists that mix numbers and text.", "make a thing for them, like: thing item has name, price");
        }
        self.things.push((name, keys.unwrap_or_else(|| (1..=kinds.len()).map(|k| k.to_string()).collect())));
        self.tf.push(kinds.iter().map(|k| Some(*k)).collect());
        self.changed = true;
        Ok(self.things.len() - 1)
    }
    fn is_row(&self, t: Ty) -> bool {
        matches!(t, Ty::Thing(i) if self.things[i as usize].0.starts_with("row__"))
    }
    // is it a dictionary that mixes kinds, like  {name: "Sam", age: 16}
    fn is_rec(&self, t: Ty) -> bool {
        matches!(t, Ty::Thing(i) if self.things[i as usize].0.starts_with("rec__"))
    }
    // row[2]  as a part of the row
    fn row_part(&self, t: Ty, o: &Expr, i: &Expr) -> R<Option<Expr>> {
        let Ty::Thing(k) = t else { return Ok(None) };
        if self.is_rec(t) {
            let parts = &self.things[k as usize].1;
            return match i {
                Expr::Str(s) if parts.iter().any(|p| p.eq_ignore_ascii_case(s)) => Ok(Some(Expr::Dot(b(o.clone()), s.clone(), None))),
                Expr::Str(s) => Err(dg(self.ln, format!("There's no `{}` in this dictionary. It has: {}", s, parts.join(", ")), format!("put it in from the start, like: {{{}: ..., {}: ...}}", parts[0], s)).hl(s)),
                _ => Err(dg(self.ln, "This dictionary mixes numbers and text, so each key has its own kind and I need to know which one you mean.", format!("write the key, like: person[\"{}\"]", parts[0]))),
            };
        }
        if !self.is_row(t) {
            return Ok(None);
        }
        let n = self.things[k as usize].1.len();
        match i {
            Expr::Num(x) if x.fract() == 0.0 && *x >= 0.0 && *x < n as f64 => Ok(Some(Expr::Dot(b(o.clone()), format!("{}", x + 1.0), None))),
            Expr::Num(x) => Err(dg(self.ln, format!("This list has {} things in it, so there's no number {}.", n, x), format!("the first one is number 0, and the last one is number {}.", n - 1))),
            _ => Err(dg(self.ln, "This list mixes numbers and text, so each place has its own kind and I need to know which one you mean.", "write its number, like: row[2]   or give the places names: loop name, price in rows")),
        }
    }
    fn make_thing(&mut self, ti: usize, vals: Vec<V>) -> R<V> {
        let (tn, parts) = self.things[ti].clone();
        let mut codes = Vec::new();
        let mut known = true;
        for (k, v) in vals.into_iter().enumerate() {
            let Some((t, c)) = v else {
                known = false;
                continue;
            };
            if t == Ty::No && self.fin && matches!(self.tf[ti][k], None | Some(Ty::No)) {
                return Err(dg(self.ln, format!("The part `{}` of a {} is only ever `nothing`, so I can't tell what goes in it.", parts[k], tn), format!("put a thing in it somewhere, like: p.{} = {}(...)", parts[k], tn)).hl("nothing"));
            }
            let code = match self.tf[ti][k] {
                None => {
                    self.tf[ti][k] = Some(t);
                    self.changed = true;
                    c
                }
                Some(ft) => match merge(ft, t) {
                    Some(m) => {
                        if m != ft {
                            self.tf[ti][k] = Some(m);
                            self.changed = true;
                        }
                        c
                    }
                    None => self.fit(ft, (t, c), &format!("{}.{}", tn, parts[k]))?,
                },
            };
            codes.push(format!("f_{}: {}", rid(&parts[k]), code));
        }
        if !known {
            return Ok(None);
        }
        let code = if self.js { format!("({{ $t: {:?}, {} }})", plain(&tn), codes.join(", ")) } else { format!("mkth(T{} {{ {} }})", ti, codes.join(", ")) };
        Ok(Some((Ty::Thing(ti as u8), code)))
    }

    // built-in words that look different in a browser page; None = same as the exe version
    fn call_js(&mut self, n: &str, a: &mut Vec<(Ty, String)>) -> R<Option<(Ty, String)>> {
        let ln = self.ln;
        Ok(Some(match n {
            "print" => {
                let mut parts = Vec::new();
                for v in a.drain(..) {
                    parts.push(self.txt(v)?);
                }
                (Ty::Unit, if parts.len() == 1 { format!("say({})", parts[0]) } else { format!("say([{}].join(\" \"))", parts.join(", ")) })
            }
            "ask" | "input" => {
                let p = if a.is_empty() { "\"\"".to_string() } else { self.txt(a.remove(0))? };
                (Ty::Text, format!("(await ask({}))", p))
            }
            "int.input" => {
                let p = if a.is_empty() { "\"\"".to_string() } else { self.txt(a.remove(0))? };
                (Ty::Num, format!("(await askInt({}))", p))
            }
            "round" if a.len() == 2 => {
                let x = self.num(a.remove(0))?;
                (Ty::Num, format!("round_to({}, {})", x, self.num(a.remove(0))?))
            }
            "today" => (Ty::Text, "today_txt()".into()),
            "timenow" => (Ty::Text, "time_txt()".into()),
            "say" => (Ty::Unit, format!("speak({})", self.txt(a.remove(0))?)),
            "secret" => (Ty::Text, format!("secret({}, {})", self.num(a.remove(0))?, self.ln)),
            "hash" => (Ty::Text, format!("sha256({})", self.txt(a.remove(0))?)),
            "seal" => (Ty::Text, format!("sign_txt({}, {}, {})", self.txt(a.remove(0))?, self.txt(a.remove(0))?, self.ln)),
            "sealed" => (Ty::Bool, format!("signed_ok({}, {}, {}, {})", self.txt(a.remove(0))?, self.txt(a.remove(0))?, self.txt(a.remove(0))?, self.ln)),
            "round" => (Ty::Num, format!("rround({})", self.num(a.remove(0))?)),
            "sqrt" | "abs" | "floor" => (Ty::Num, format!("Math.{}({})", n, self.num(a.remove(0))?)),
            "sin" | "cos" => (Ty::Num, format!("Math.{}(({}) * (Math.PI / 180))", n, self.num(a.remove(0))?)),
            "length" => {
                if matches!(a[0].0, Ty::Thing(_)) {
                    return Ok(None);
                }
                let v = a.remove(0);
                if matches!(v.0, Ty::Dict(_)) {
                    (Ty::Num, format!("({}).size", v.1))
                } else if matches!(v.0, Ty::List(_)) {
                    (Ty::Num, format!("({}).length", v.1))
                } else {
                    (Ty::Num, format!("tlen({})", self.txt(v)?))
                }
            }
            "wait" => (Ty::Unit, format!("(await wait({}))", self.num(a.remove(0))?)),
            "list" => {
                let mut e = E::Unknown;
                for v in a.iter() {
                    match to_elem(v.0).and_then(|x| merge_e(e, x)) {
                        Some(m) => e = m,
                        None => return Ok(None), // the exe path gives the right mistake
                    }
                }
                let codes: Vec<String> = a.drain(..).map(|v| v.1).collect();
                (Ty::List(e), format!("[{}]", codes.join(", ")))
            }
            "beep" => (Ty::Unit, "(await beep())".into()),
            "sound" => {
                let f = self.num(a.remove(0))?;
                let d = self.num(a.remove(0))?;
                (Ty::Unit, format!("(await sound({}, {}))", f, d))
            }
            "circle" | "box" | "line" | "write" | "cube" | "ball" | "block" | "cone" | "tube" | "sparks" | "triangle" | "roundbox" => {
                let need = shape_arity(n).unwrap();
                let colour = if a.len() > need { Some(self.txt(a.pop().unwrap())?) } else { None };
                let mut ns = Vec::new();
                while !a.is_empty() {
                    let v = a.remove(0);
                    ns.push(if n == "write" && a.is_empty() { self.txt(v)? } else { self.num(v)? });
                }
                let draw = format!("w_{}({}, {})", n, ns.join(", "), ln);
                (Ty::Unit, match colour {
                    Some(c) => format!("(w_color({}, {}), {})", c, ln, draw),
                    None => draw,
                })
            }
            "show" => {
                self.saw_show = true;
                (Ty::Unit, format!("(await w_show({}))", ln))
            }
            _ => return Ok(None),
        }))
    }

    // together(work, items): check work can run on many cores, and make the call for one item `x`
    // read_things(cake, text): JSON text as a list of your own things
    fn read_things(&mut self, n: &str, a: &[Expr]) -> R<V> {
        let Expr::Str(tn) = &a[0] else { unreachable!() };
        let Some(i) = self.things.iter().position(|t| t.0 == *tn).or_else(|| self.things.iter().position(|t| plain(&t.0) == plain(tn))) else {
            return Err(dg(self.ln, format!("`{}` is a function, and `{}` needs one of your things.", tn, n), format!("make a thing first, like:  thing cake has name, price   and then:  {}(cake, ...)", n)).hl(tn));
        };
        for (k, p) in self.things[i].1.clone().iter().enumerate() {
            if self.tf[i][k].is_none() {
                self.tf[i][k] = match sugar::ready(tn, p) {
                    Some(sugar::Ready::Num(_)) => Some(Ty::Num),
                    Some(sugar::Ready::Text(_)) => Some(Ty::Text),
                    Some(sugar::Ready::Bool(_)) => Some(Ty::Bool),
                    Some(sugar::Ready::List) => Some(Ty::List(E::Unknown)),
                    None if self.fin => return Err(dg(self.ln, format!("I can't tell what kind of value `{}` holds, so I don't know how to read it.", p), format!("give it a ready-made value where the thing is made: thing {} has {} or 0  for a number,  {} or \"\"  for text", tn, p, p)).hl(tn)),
                    None => None,
                };
                self.changed |= self.tf[i][k].is_some();
            }
            if self.tf[i][k] == Some(Ty::List(E::Unknown)) {
                self.guess.push((i, k)); // text, if nothing else in the program says what's in it
            }
            if self.tf[i][k] == Some(Ty::Py) {
                return Err(dg(self.ln, format!("`{}` holds a Python value, and that can't be read from text.", p), "use numbers, text, lists, dictionaries or your own things.").hl(tn));
            }
        }
        let v = if n == "db_read" {
            let (sql, args) = match a.get(1) {
                Some(_) => match self.db_sql(n, &a[1..])? { Some(x) => x, None => return Ok(None) },
                None => (if self.js { "\"\"".to_string() } else { "String::new()".into() }, "vec![]".to_string()),
            };
            if self.tf[i].iter().any(|t| t.is_none()) {
                return Ok(None);
            }
            Some((Ty::Text, if self.js { format!("dbRows({:?}, {}, {}, [{}], {})", plain(&tn), self.db_parts(i), sql, args, self.ln) } else { format!("{{ db_table({:?}, &{}, {}); db_rows(&db_select({:?}, &{}), {}, {}) }}", plain(&tn), self.db_parts(i), self.ln, plain(&tn), sql, args, self.ln) }))
        } else {
            self.ex(&a[1])?
        };
        let Some(v) = self.need(v)? else { return Ok(None) };
        if v.0 != Ty::Text {
            return Err(dg(self.ln, format!("`{}` reads text, but this is {}.", n, tname(v.0)), format!("like: {}({}, load(\"file.txt\"))", n, tn)).hl(n));
        }
        let many = n != "read_thing";
        let v = if n == "read_csv" {
            let parts: Vec<String> = self.things[i].1.iter().map(|p| format!("{:?}", p)).collect();
            (v.0, if self.js { format!("$csvIn({}, [{}], {})", v.1, parts.join(", "), self.ln) } else { format!("csv_in(&{}, &[{}], {})", v.1, parts.join(", "), self.ln) })
        } else {
            v
        };
        let t = if many { Ty::List(E::Thing(i as u8)) } else { Ty::Thing(i as u8) };
        Ok(Some((t, if self.js { format!("$readAs({}, {}, {:?}, {})", v.1, cloud::kind_of(t), tn, self.ln) } else { format!("read_as::<{}>(&{}, {}, {:?}, {})", rty(t), v.1, if many { "J::Arr(vec![])" } else { "J::Obj(vec![])" }, tn, self.ln) })))
    }
    // the columns of a thing's table
    fn db_parts(&self, i: usize) -> String {
        let all: Vec<String> = self.things[i].1.iter().zip(&self.tf[i]).map(|(p, t)| { let k = if matches!(t, Some(Ty::Num | Ty::Bool)) { "REAL" } else { "TEXT" }; if self.js { format!("[{:?}, {:?}]", plain(p), k) } else { format!("({:?}, {:?})", plain(p), k) } }).collect();
        format!("[{}]", all.join(", "))
    }
    // the SQL, and the values for each  ?
    fn db_sql(&mut self, n: &str, a: &[Expr]) -> R<Option<(String, String)>> {
        fn joined(e: &Expr) -> bool {
            matches!(e, Expr::Bin("+", l, r) if joined(l) || joined(r) || !matches!(**l, Expr::Str(_)) || !matches!(**r, Expr::Str(_)))
        }
        if joined(&a[0]) {
            return Err(dg(self.ln, "This puts a value inside the SQL, so a stranger's text could change what the database does.", format!("write ? in its place and give the value after it, like: {}(\"... where name = ?\", name)", n)));
        }
        let v = self.ex(&a[0])?;
        let Some(sql) = self.need(v)? else { return Ok(None) };
        if sql.0 != Ty::Text {
            return self.e(format!("`{}` needs its SQL as text, but this is {}.", n, tname(sql.0)), example(n));
        }
        let mut all = Vec::new();
        for x in &a[1..] {
            let v = self.ex(x)?;
            let Some(v) = self.need(v)? else { return Ok(None) };
            all.push(match (v.0, self.js) {
                (Ty::Num | Ty::Text, true) => v.1,
                (Ty::Bool, true) => format!("+{}", v.1),
                (Ty::Num, _) => format!("DbArg::N({})", v.1),
                (Ty::Bool, _) => format!("DbArg::N({} as i32 as f64)", v.1),
                (Ty::Text, _) => format!("DbArg::T(({}).to_string())", v.1),
                (t, _) => return self.e(format!("A database can't be given {} here.", tname(t)), "give it numbers, text or yes/no. To save a whole thing, use  db_add"),
            });
        }
        let args = all.join(", ");
        Ok(Some((sql.1, if self.js { args } else { format!("vec![{}]", args) })))
    }
    fn database(&mut self, n: &str, a: &[Expr]) -> R<V> {
        let ln = self.ln;
        match n {
            "db_read" => match a.first() {
                Some(Expr::Str(_)) => self.read_things(n, a),
                _ => self.e("`db_read` needs one of your things first, so it knows what the rows are.", "like: big = db_read(order, \"where total > ?\", 100)"),
            },
            "db_begin" | "db_keep" | "db_undo" => {
                if self.js {
                    return Err(dg(ln, "`all or nothing` only works in a program on a computer so far, not online.", "make it an exe:  lakerek build file.lak"));
                }
                Ok(Some((Ty::Unit, format!("{}({})", n, ln))))
            }
            "db_run" | "db_number" | "db_text" => {
                if a.is_empty() {
                    return self.e(format!("`{}` needs some SQL.", n), format!("like: {}", example(n)));
                }
                let Some((sql, args)) = self.db_sql(n, a)? else { return Ok(None) };
                let t = if n == "db_text" { Ty::Text } else { Ty::Num };
                let f = if self.js { match n { "db_run" => "dbRun", "db_number" => "dbNumber", _ => "dbText" } } else { n };
                Ok(Some((t, if self.js { format!("{}({}, [{}], {})", f, sql, args, ln) } else { format!("{}(&{}, {}, {})", f, sql, args, ln) })))
            }
            _ => {
                if a.len() != 1 {
                    return self.e(format!("`{}` takes one thing.", n), format!("like: {}", example(n)));
                }
                let v = self.ex(&a[0])?;
                let Some(v) = self.need(v)? else { return Ok(None) };
                let Ty::Thing(i) = v.0 else {
                    return self.e(format!("`{}` works with one of your things, but this is {}.", n, tname(v.0)), format!("like: {}", example(n)));
                };
                let i = i as usize;
                let tn = plain(&self.things[i].0).to_string();
                if self.is_row(v.0) || self.is_rec(v.0) || self.things[i].1[0].starts_with("as_") {
                    return self.e("A database keeps things that you made with `thing`.", "like: thing order has id as number, name as text");
                }
                let id = self.things[i].1.iter().zip(&self.tf[i]).any(|(p, t)| plain(p) == "id" && *t == Some(Ty::Num));
                if n != "db_add" && !id && self.fin {
                    return self.e(format!("`{}` finds a {} by its `id`, and this thing has none.", n, tn), format!("add it to its line:  thing {} has id or 0, ...", tn));
                }
                if self.tf[i].iter().any(|t| t.is_none()) || !id && n != "db_add" {
                    return Ok(None);
                }
                let parts = self.db_parts(i);
                let unit = if n == "db_add" { Ty::Num } else { Ty::Unit };
                Ok(Some((unit, if self.js {
                    match n {
                        "db_add" => format!("dbAdd({:?}, {}, {}, {}, {})", tn, parts, v.1, id, ln),
                        "db_change" => format!("dbChange({:?}, {}, {}, {})", tn, parts, v.1, ln),
                        _ => format!("dbRemove({:?}, {}, {}, {})", tn, parts, v.1, ln),
                    }
                } else {
                    let get = format!("let x = {}; db_table({:?}, &{}, {ln});", v.1, tn, parts);
                    match n {
                        "db_add" => format!("{{ {get} let json = x.get({ln}).js(); let id = db_add({:?}, &json, {ln}); {} id }}", tn, if id { format!("x.get_mut({ln}).f_id = id;") } else { String::new() }),
                        "db_change" => format!("{{ {get} let json = x.get({ln}).js(); db_change({:?}, &json, {ln}); }}", tn),
                        _ => format!("{{ {get} let id = x.get({ln}).f_id; db_remove({:?}, id, {ln}); }}", tn),
                    }
                })))
            }
        }
    }
    fn together(&mut self, a: &[Expr]) -> R<V> {
        let (Some(Expr::Str(f)), Some(list)) = (a.first().cloned(), a.get(1)) else { unreachable!() };
        if self.things.iter().any(|t| t.0 == f) || f.contains('.') {
            return Err(dg(self.ln, "`together` needs one of your functions.", "like: results = together(square, numbers)").hl("together"));
        }
        if let Some(why) = self.impure.get(&f) {
            return Err(dg(self.ln, format!("`{}` can't run on many cores at once: {}.", f, why), "give it everything it needs as inputs, and only use its own variables.").hl(&f));
        }
        if self.fnames[&f].len() != 1 {
            return Err(dg(self.ln, format!("`{}` must take exactly one input: each thing from the list.", f), format!("like: function {} n = n * n", f)).hl(&f));
        }
        let lv = self.ex(list)?;
        let Some((lt, lc)) = self.need(lv)? else { return Ok(None) };
        let e = match lt {
            Ty::List(e @ (E::Num | E::Text)) => e,
            Ty::List(E::Unknown) => return Ok(None),
            _ => return Err(dg(self.ln, "`together` works on a list of numbers or a list of text.", "like: results = together(square, list(1, 2, 3))").hl("together")),
        };
        let ety = if e == E::Num { Ty::Num } else { Ty::Text };
        let Some((rt, call)) = self.call_user(&f, vec![Some((ety, "x".to_string()))])? else { return Ok(None) };
        let re = match rt {
            Ty::Num => E::Num,
            Ty::Text => E::Text,
            Ty::Bool => E::Bool,
            _ => return Err(dg(self.ln, format!("`{}` must give back a number, text or true/false for `together`.", f), "use return to give back one value.").hl(&f)),
        };
        Ok(Some((
            Ty::List(re),
            if self.js {
                format!("(await (async () => {{ const r = []; for (const x of {}) r.push({}); return r; }})())", lc, call)
            } else {
                format!("newlst(par_map(g, ({}).borrow().clone(), |g: &mut G, x| {}))", lc, call)
            },
        )))
    }

    // what a function that makes promises checks before it runs, when it's called from code that isn't proven
    fn entry_checks(&mut self, f: &Func, np: usize) -> R<String> {
        let mut s = String::new();
        let short = f.name.split('.').last().unwrap().to_string();
        let ps: Vec<(String, Ty)> = self.params[..np].iter().map(|(n, t)| (n.clone(), t.unwrap())).collect();
        // for a `when` block it's the visitor's mistake, so they get a polite 400 and the server keeps going
        let route = f.name.starts_with("when_");
        for (n, t) in &ps {
            let v = format!("l_{}", rid(n));
            let mut one = |what: String, code: String| {
                let m = format!("`{}` needs {} to be a normal number.", short, what);
                s.push_str(&if self.js { format!("if (!({})) die(at, {:?}, \"\");\n", code, m) } else { format!("if !({}) {{ die(at, {:?}.to_string(), \"check where that number comes from.\"); }}\n", code, m) });
            };
            match t {
                Ty::Num => one(format!("`{}`", n), if self.js { format!("Number.isFinite({})", v) } else { format!("{}.is_finite()", v) }),
                Ty::List(E::Num) => one(format!("everything in `{}`", n), if self.js { format!("{}.every(Number.isFinite)", v) } else { format!("{}.borrow().iter().all(|x| x.is_finite())", v) }),
                Ty::Thing(i) => {
                    let (_, parts) = self.things[*i as usize].clone();
                    for (p, pt) in parts.iter().zip(self.tf[*i as usize].clone()) {
                        if pt == Some(Ty::Num) {
                            one(format!("`{}.{}`", n, p), if self.js { format!("Number.isFinite(thf({}, at).f_{})", v, rid(p)) } else { format!("{}.get(at).f_{}.is_finite()", v, rid(p)) });
                        }
                    }
                }
                _ => {}
            }
        }
        let vals: Vec<(String, String)> = ps.iter().filter(|(_, t)| !matches!(t, Ty::Thing(_))).filter_map(|(n, t)| {
            let v = format!("l_{}", rid(n));
            if self.js { Some((n.clone(), format!("show1({})", v))) } else { self.vshow(*t, &v).map(|c| (n.clone(), c)) }
        }).collect();
        (self.trust, self.guard) = (true, Some(rid(&f.name)));
        for st in &f.body {
            let S::Needs(e) = &st.s else { continue };
            self.ln = st.line;
            let v = self.ex(e)?;
            let Some(v) = self.need(v)? else { continue };
            let cond = self.cond(v, "needs")?;
            let text = self.src.get(st.line - 1).map(|l| split_comment(l).0.trim().trim_start_matches("needs").trim().to_string()).unwrap_or_default();
            let m = if route { format!("This needs: {}", text) } else { format!("`{}` can't be used like this. It needs: {}", short, text) };
            s.push_str(&if self.js {
                let shown: Vec<String> = vals.iter().map(|(n, c)| format!("{:?} + {}", format!("{} = ", n), c)).collect();
                format!("if (!({})) die(at, {:?} + \"   (\" + [{}].join(\", \") + \")\", \"check the values before this line, like: if ...\");\n", cond, m, shown.join(", "))
            } else {
                let holes = vals.iter().map(|(n, _)| format!("{} = {{}}", n)).collect::<Vec<_>>().join(", ");
                let shown: String = vals.iter().map(|(_, c)| format!(", {}", c)).collect();
                format!("if !({}) {{ die(at, format!(\"{{}}   ({})\", {:?}{}), \"check the values before this line, like: if ...\"); }}\n", cond, holes, m, shown)
            });
        }
        (self.trust, self.guard) = (false, None);
        if route {
            s = s.replace("die(at, ", "api_needs(at, ");
        }
        Ok(s)
    }

    // a value shown in the debugger
    // native code with  saved  variables, and not a test
    fn keeping(&self) -> bool {
        !self.js && !self.saved.is_empty() && !TEST_MODE.load(std::sync::atomic::Ordering::Relaxed)
    }
    fn keeps(&self, first: &str, code: String) -> String {
        if self.keeping() { format!("{{ {}; {} }}", first, code) } else { code }
    }
    fn vshow(&self, t: Ty, code: &str) -> Option<String> {
        Some(match t {
            Ty::Num => format!("numtxt({})", code),
            Ty::Text => format!("format!(\"{{:?}}\", {})", code),
            Ty::Bool => format!("booltxt({})", code),
            Ty::Py => format!("py_s(&{})", code),
            Ty::Unit => return None,
            Ty::List(_) if code.starts_with("newlst(Vec::new())") => "String::from(\"[]\")".into(),
            _ => format!("({}).show()", code),
        })
    }
    // the variables of the function we're in, for the debugger
    fn locals_code(&self) -> String {
        if self.js {
            let v: Vec<String> = self.params.iter().filter(|p| p.1.is_some()).map(|(n, _)| format!("[{:?}, show1(l_{})]", n, rid(n))).collect();
            // and the names of the loops we're in
            let mut v = v;
            if self.watch {
                for (n, k, e) in &self.names {
                    v.push(format!("[{:?}, show1({}{k})]", n, if e.is_some() { "it" } else if self.spans.contains(k) { "v" } else { "c" }));
                }
            }
            return format!("[{}]", v.join(", "));
        }
        let mut v: Vec<String> = self.params.iter().filter_map(|(n, t)| t.and_then(|t| self.vshow(t, &format!("l_{}", rid(n)))).map(|c| format!("({:?}, {})", n, c))).collect();
        // and the names of the loops we're in, for the debugger
        if self.debug {
            let count = |k: usize| format!("{}{}", if self.spans.contains(&k) { "v" } else { "c" }, k);
            let mut loops: Vec<(String, Ty, String)> = self.names.iter().map(|(n, k, e)| (n.clone(), e.map_or(Ty::Num, elem), if e.is_some() { format!("it{}", k) } else { count(*k) })).collect();
            if let Some(&(k, e)) = self.items.last().filter(|x| !self.names.iter().any(|n| n.1 == x.0)) {
                loops.push(("item".into(), elem(e), format!("it{}", k)));
            }
            if self.counted > 0 {
                loops.push(("count".into(), Ty::Num, format!("c{}", self.counted)));
            }
            loops.retain(|(n, _, _)| n != "count" && n != "item" || !self.assigned.contains(n));
            v.extend(loops.iter().filter_map(|(n, t, c)| self.vshow(*t, c).map(|c| format!("({:?}, {})", n, c))));
        }
        format!("&|| vec![{}]", v.join(", "))
    }

    fn block(&mut self, b: &[St]) -> R<String> {
        let mut s = String::new();
        let from = std::mem::take(&mut self.if_line);
        for (i, st) in b.iter().enumerate() {
            self.ln = st.line;
            if self.watch && !matches!(st.s, S::Name(_)) && !(i == 0 && st.line == from) && st.line <= LIB.with(|l| l.borrow().from) && (i == 0 || b[i - 1].line != st.line) {
                s.push_str(&format!("$see({}, g, {});\n", st.line, self.locals_code()));
            }
            if !self.js && trust::COVER.load(std::sync::atomic::Ordering::Relaxed) && st.line <= LIB.with(|l| l.borrow().from) && !matches!(st.s, S::Name(_)) && !self.cur.as_deref().map_or(true, |f| f.starts_with("lak_test_")) {
                s.push_str(&trust::mark(st.line));
            }
            if self.debug && st.line <= LIB.with(|l| l.borrow().from) {
                s.push_str(&format!("dbg_line({}, g, {});\n", st.line, self.locals_code()));
            }
            if self.tasks && !self.js && std::ptr::eq(st, &b[0]) {
                s.push_str("gil_tick(g);\n");
            }
            s.push_str(&self.st(st)?);
            s.push('\n');
        }
        Ok(s)
    }

    fn need(&self, v: V) -> R<V> {
        if v.is_none() && self.fin {
            return self.e("I couldn't work out what kind of value this is.", "give every variable on this line a value first.");
        }
        Ok(v)
    }

    // a page line. The exe never shows pages, so there it's only checked for mistakes
    fn page_code(&mut self, u: &Ui, body: &[St]) -> R<String> {
        let ln = self.ln;
        let kind = u.kind;
        let mut vals = Vec::new();
        for a in &u.args {
            match self.ex(a)? {
                Some(v) => vals.push(v),
                None => return Ok(String::new()),
            }
        }
        let mut props = vec![format!("line: {}", ln)];
        if !u.look.is_empty() {
            props.push(format!("look: {:?}", u.look));
        }
        let mut holds = None; // what kind of value a box can put in its place
        let mut words = String::from("\"\"");
        let mut about = String::from("\"\"");
        match kind {
            "slider" => {
                let to = self.num(vals.remove(1))?;
                let from = self.num(vals.remove(0))?;
                props.push(format!("from: {}, to: {}, whole: Number.isInteger({}) && Number.isInteger({}) && {} - {} > 1", from, to, from, to, to, from));
            }
            "theme" => {
                const THEMES: &[&str] = &["dark", "light", "auto", "midnight", "charcoal", "ocean", "forest", "paper", "candy", "lavender"];
                if let Some(Expr::Str(n)) = u.args.first().filter(|a| matches!(a, Expr::Str(n) if !THEMES.contains(&n.to_lowercase().as_str()))) {
                    let d = dg(ln, format!("I don't know the theme \"{}\".", n), format!("use one of: {}", THEMES.join(", "))).hl(n);
                    return Err(match suggest(n, THEMES.iter().copied()) { Some(s) => Diag { fix: format!("did you mean \"{}\"?", s), ..d }.swap(&s), None => d });
                }
                props.push(format!("how: {}", self.txt(vals.remove(0))?));
                for name in ["main", "back"] {
                    if !vals.is_empty() { props.push(format!("{}: {}", name, self.txt(vals.remove(0))?)) }
                }
            }
            "grid" if !vals.is_empty() => props.push(format!("across: {}", self.num(vals.remove(0))?)),
            "app" => {
                let (Some(Expr::Str(name)), Some(Expr::Str(icon))) = (u.args.first(), u.args.get(1)) else {
                    return self.e("`app` needs its name and its icon written right here, in quotes.", "like: app \"My app\" \"icon.png\"");
                };
                APP.with(|a| *a.borrow_mut() = Some((name.clone(), icon.clone())));
                props.push(format!("name: {}, icon: {}, file: $FILE", self.txt(vals.remove(0))?, self.txt(vals.remove(0))?));
            }
            "model" => {
                let v = vals.remove(0);
                let v_text = v.0 == Ty::Text;
                match v.0 {
                    Ty::List(E::Num) => props.push(format!("pts: {}", v.1)),
                    Ty::List(E::Unknown) => return Ok(String::new()),
                    Ty::Text => props.push(format!("src: {}", v.1)),
                    t => return self.e(format!("`model` shows a .glb file or a list of triangles, but this is {}.", tname(t)), "like: model \"boat.glb\" \"A little boat\""),
                }
                if u.look.iter().any(|l| l == "wires") {
                    if v_text {
                        return self.e("`wires` draws the lines of a list of triangles, not of a .glb file.", "like: model shape \"A knot\" orange wires");
                    }
                    props.push("wire: 1".into());
                }
                if vals.len() == 3 {
                    let v = vals.remove(2);
                    if v.0 != Ty::Bool {
                        return self.e(format!("The last part of `model` is yes or no (does it glow?), but this is {}.", tname(v.0)), "like: model shape \"A lamp\" colours yes");
                    }
                    props.push(format!("glow: {}", v.1));
                }
                if vals.len() == 2 {
                    let v = vals.remove(1);
                    if let Ty::List(E::Num | E::Unknown) = v.0 {
                        props.push(format!("dye: {}", v.1));
                    } else {
                        props.push(format!("paint: {}", self.txt(v)?));
                    }
                } else if let Some(c) = u.look.iter().find(|l| COLOURS.contains(&l.as_str())) {
                    props.push(format!("paint: {:?}", c));
                }
            }
            "choose" | "tabs" => {
                let v = vals.remove(0);
                let Ty::List(e) = v.0 else { return self.e(format!("`{}` picks from a list, but this is {}.", kind, tname(v.0)), format!("like: {}", page_like(kind))) };
                if kind == "tabs" && !vals.is_empty() {
                    let n = vals.remove(0);
                    let Ty::List(_) = n.0 else { return self.e("The second part of `tabs` is a list of the words to show.", "like: tabs where [\"Shop\", \"Cart\"] [\"Shop\", \"Cart (2)\"]") };
                    props.push(format!("names: {}", n.1));
                }
                if e == E::Unknown {
                    return Ok(String::new());
                }
                props.push(format!("list: {}", v.1));
                holds = Some(elem(e));
                if let Some(n) = &u.bind {
                    self.set_var(n, (elem(e), "$v".into()))?;
                }
            }
            "stars" => props.push(format!("now: {}", self.num(vals.remove(0))?)),
            "slides" => {
                let v = vals.remove(0);
                if !matches!(v.0, Ty::List(E::Text | E::Unknown)) {
                    return self.e(format!("`slides` needs a list of pictures, but this is {}.", tname(v.0)), "like: slides [\"mug.jpg\", \"boat.jpg\"] \"Things we made\"");
                }
                props.push(format!("pics: {}", v.1));
            }
            "countdown" => {
                if let Some(Expr::Str(s)) = u.args.first() {
                    let b = s.as_bytes();
                    if !(b.len() >= 10 && b[4] == b'-' && b[7] == b'-' && b[..4].iter().all(|x| x.is_ascii_digit())) {
                        return Err(dg(ln, format!("\"{}\" isn't a day I can count down to.", s), "write the year, the month and the day, like \"2027-01-01\", or with a time: \"2027-01-01 18:00\"").hl(s));
                    }
                }
                props.push(format!("to: {}", self.txt(vals.remove(0))?));
            }
            "video" => props.push(format!("url: {}", self.txt(vals.remove(0))?)),
            "progress" => {
                let (now, full) = (self.num(vals.remove(0))?, self.num(vals.remove(0))?);
                props.push(format!("now: {}, full: {}", now, full));
            }
            "table" => {
                let v = vals.remove(0);
                let mut heads = "null".to_string();
                match v.0 {
                    Ty::List(E::Thing(i)) => {
                        let (tn, parts) = self.things[i as usize].clone();
                        if let Some(Expr::Str(s)) = u.args.get(1) {
                            for w in s.split([' ', ',']).filter(|w| !w.is_empty()) {
                                if !parts.iter().any(|p| p.eq_ignore_ascii_case(w)) {
                                    let d = dg(ln, format!("A {} has no part called `{}`.", tn, w), format!("its parts are: {}", parts.join(", "))).hl(w);
                                    return Err(match suggest(&w.to_lowercase(), parts.iter().map(|p| p.as_str())) {
                                        Some(s) => d.swap(&s),
                                        None => d,
                                    });
                                }
                            }
                        }
                        heads = if tn.starts_with("row__") { "null".into() } else { format!("[{}]", parts.iter().map(|p| format!("[{:?}, {:?}]", p, rid(p))).collect::<Vec<_>>().join(", ")) };
                    }
                    Ty::List(_) | Ty::Dict(_) => {}
                    t => return self.e(format!("`table` shows a list, but this is {}.", tname(t)), "like: table orders   or   table orders \"name price\""),
                }
                props.push(format!("rows: {}, heads: {}, pick: {}", v.1, heads, if vals.is_empty() { "\"\"".into() } else { self.txt(vals.remove(0))? }));
            }
            "tracker" => {
                let v = vals.remove(0);
                if !matches!(v.0, Ty::List(E::Text | E::Unknown)) {
                    return self.e(format!("`tracker` needs a list of steps, but this is {}.", tname(v.0)), "like: tracker [\"Ordered\", \"Printing\", \"Delivered\"] 2");
                }
                props.push(format!("steps: {}, now: {}", v.1, self.num(vals.remove(0))?));
            }
            "every" => props.push(format!("secs: {}", self.num(vals.remove(0))?)),
            "qr_code" => props.push(format!("rows: {}", vals.remove(0).1)),
            "before_after" => props.push(format!("one: {}, two: {}", self.txt(vals.remove(0))?, self.txt(vals.remove(0))?)),
            "chart" | "pie_chart" | "line_chart" => {
                let v = vals.remove(0);
                let (names, nums) = match v.0 {
                    Ty::List(E::Num) => ("null".to_string(), v.1),
                    Ty::List(E::Unknown) | Ty::Dict(E::Unknown) => ("null".to_string(), "[]".to_string()),
                    Ty::Dict(E::Num) => (format!("[...{}.keys()]", v.1), format!("[...{}.values()]", v.1)),
                    t => return self.e(format!("`{}` draws a list of numbers, but this is {}.", kind, tname(t)), format!("like: {} [3, 7, 5] [\"Mon\", \"Tue\", \"Wed\"]", kind)),
                };
                let names = if matches!(vals.first(), Some((Ty::List(_), _))) { vals.remove(0).1 } else { names };
                props.push(format!("names: {}, nums: {}", names, nums));
            }
            // the words written in quotes can hold **bold** and [links](/there); what's in a variable is shown as it is
            "tag" | "tagline" => {
                props.push(format!("sel: {}", self.txt(vals.remove(0))?));
                if !vals.is_empty() {
                    let v = vals.remove(0);
                    let mut bits = Vec::new();
                    leaves(&u.args[1], &mut bits);
                    let quoted = bits.iter().any(|b| matches!(b, Expr::Str(s) if s.contains(['*', '[', '\\'])));
                    if let Expr::Call(n, a) = &u.args[1] {
                        if n == "rich" && a.len() == 1 && builtin("rich").is_some() {
                            props.push(format!("rich: {}", self.txt(v)?));
                            return self.page_end(kind, &props, "", "", body, ln);
                        }
                    }
                    if quoted {
                        let mut code = Vec::new();
                        for b in bits {
                            let Some(x) = self.ex(b)? else { return Ok(String::new()) };
                            let x = self.txt(x)?;
                            code.push(if matches!(b, Expr::Str(_)) { x } else { format!("$plain({})", x) });
                        }
                        props.push(format!("rich: {}", code.join(" + ")));
                    } else {
                        props.push(format!("text: {}", self.txt(v)?));
                    }
                }
                return self.page_end(kind, &props, "", "", body, ln);
            }
            "set" => {
                let name = self.txt(vals.remove(0))?;
                let v = vals.remove(0);
                let v = if v.0 == Ty::Bool { v.1 } else { self.txt(v)? };
                props.push(format!("{}, {}", name, v));
                return self.page_end(kind, &props, "", "", body, ln);
            }
            "field" => {
                props.push(format!("sel: {}", self.txt(vals.remove(0))?));
                // dictionary("s", "Small", "l", "Large"): people see Small, the variable gets s
                if let Some(Ty::Dict(_)) = vals.first().map(|v| v.0) {
                    let v = vals.remove(0);
                    if v.0 == Ty::Dict(E::Unknown) {
                        return Ok(String::new());
                    }
                    props.push(format!("list: [...{}.keys()], names: [...{}.values()]", v.1, v.1));
                    holds = Some(Ty::Text);
                    if let Some(n) = &u.bind {
                        self.set_var(n, (Ty::Text, "$v".into()))?;
                    }
                } else if let Some(Ty::List(_)) = vals.first().map(|v| v.0) {
                    let v = vals.remove(0);
                    let Ty::List(e) = v.0 else { unreachable!() };
                    if e == E::Unknown {
                        return Ok(String::new());
                    }
                    props.push(format!("list: {}", v.1));
                    holds = Some(elem(e));
                    if let Some(n) = &u.bind {
                        self.set_var(n, (elem(e), "$v".into()))?;
                    }
                }
            }
            "style" => {
                let Some(Expr::Str(f)) = u.args.first() else {
                    return self.e("`style` needs the file's address written right here, in quotes.", "like: style \"/look.css\"");
                };
                STYLES.with(|s| if !s.borrow().contains(f) { s.borrow_mut().push(f.clone()) });
            }
            "drawing" => {
                let Some(Expr::Str(f)) = u.args.first() else {
                    return self.e("`drawing` needs the file's name written right here, in quotes.", "like: drawing \"icons/cart.svg\"");
                };
                DRAWINGS.with(|s| if !s.borrow().contains(f) { s.borrow_mut().push(f.clone()) });
            }
            "page" if vals.len() == 2 => about = self.txt(vals.remove(1))?,
            "picture" | "link" => {
                let (a, z) = (self.txt(vals.remove(0))?, self.txt(vals.remove(0))?);
                props.push(if kind == "picture" { format!("url: {}, text: {}", a, z) } else { format!("text: {}, url: {}", a, z) });
            }
            _ => {}
        }
        if !vals.is_empty() {
            let mut ts = Vec::new();
            for v in vals {
                ts.push(self.txt(v)?);
            }
            words = if ts.len() == 1 { ts.pop().unwrap() } else { format!("[{}].join(\" \")", ts.join(", ")) };
        }
        if !matches!(kind, "picture" | "link") {
            props.push(format!("text: {}", words));
        }
        if let Some(n) = &u.bind {
            if self.params.iter().any(|p| p.0 == *n) {
                return Err(dg(ln, format!("`{}` belongs to this function, so it's forgotten when the page redraws.", n), "use a variable that gets its first value in the main program.").hl(n));
            }
            let t = match (kind, self.vars.get(n)) {
                ("slider" | "rate", _) => Ty::Num,
                ("checkbox" | "popup", _) => Ty::Bool,
                ("field", Some(Ty::Bool)) => Ty::Bool,
                (_, Some(t)) => *t,
                _ => Ty::Text,
            };
            if matches!(kind, "textbox" | "date" | "photo") && t != Ty::Text {
                return Err(dg(ln, format!("`{}` puts text in its variable, but `{}` holds {}.", kind, n, tname(t)), format!("make it empty text first, like: {} = \"\"", n)).hl(n));
            }
            if kind == "robot_check" && t != Ty::Text {
                return Err(dg(ln, format!("`robot_check` puts text in its variable, but `{}` holds {}.", n, tname(t)), "make it empty text first, like: token = \"\"").hl(n));
            }
            if kind == "input" && !matches!(t, Ty::Num | Ty::Text) {
                return Err(dg(ln, format!("`input` works with text or a number, but `{}` holds {}.", n, tname(t)), "use  checkbox  for true/false, or  choose  to pick from a list.").hl(n));
            }
            let set = self.set_var(n, (t, "$v".into()))?;
            props.push(format!("get: () => g.v_{}, set: async $v => {{ {} }}", rid(n), set));
        }
        if let Some(p) = &u.place {
            let now = self.ex(p)?;
            let t = match (kind, &now, holds) {
                ("slider" | "rate", ..) => Ty::Num,
                ("checkbox" | "popup", ..) => Ty::Bool,
                (_, _, Some(t)) => t,
                (_, Some(v), _) => v.0,
                _ if self.fin => Ty::Text,
                _ => return Ok(String::new()), // its kind isn't known yet
            };
            if matches!(kind, "textbox" | "date" | "photo") && t != Ty::Text {
                return Err(dg(ln, format!("`{}` works with text, but `{}` holds {}.", kind, place_name(p), tname(t)), "make it hold text.").hl(&place_name(p)));
            }
            if matches!(kind, "input" | "field") && holds.is_none() && !matches!(t, Ty::Num | Ty::Text) && !(kind == "field" && t == Ty::Bool) {
                return Err(dg(ln, format!("`{}` works with text or a number, but `{}` holds {}.", kind, place_name(p), tname(t)), "use  checkbox  for true/false, or  choose  to pick from a list.").hl(&place_name(p)));
            }
            let set = self.put(p, (t, "$v".into()), &Expr::Bool(true))?;
            let Some(now) = self.need(now)? else { return Ok(String::new()) };
            if self.js && now.1.contains("await ") {
                return Err(dg(ln, "This box can't change something that has to be worked out first.", "give it a name on the line above, then use that name here."));
            }
            let (code, own, was) = self.keep(format!("{{ get: () => {}, set: async $v => {{ {} }} }}", now.1, set), &[]);
            props.push(format!("...(({}) => ({}))({})", own, code, was));
        }
        self.page_end(kind, &props, &words, &about, body, ln)
    }
    // code that runs later, with the values it has to remember from now:  the code, their names, what they are now
    fn keep(&self, mut inner: String, body: &[St]) -> (String, String, String) {
        // a button made in a loop remembers what this function's variables were when it was made
        let mut own: Vec<String> = Vec::new();
        for w in inner.split(|c: char| !c.is_alphanumeric() && c != '_') {
            if w.starts_with("l_") && !own.iter().any(|o| o == w) && self.params.iter().any(|p| format!("l_{}", rid(&p.0)) == w) {
                own.push(w.to_string());
            }
        }
        // ...and what this round's own variables were, like  loop friend in friends
        let mut now = own.clone();
        let mut changed = HashSet::new();
        collect_assigned(body, &mut changed, &[]);
        let mut mine: Vec<&String> = self.rounds.iter().flatten().filter(|n| !changed.contains(*n)).collect();
        mine.sort();
        mine.dedup();
        for n in mine {
            let (code, used) = swap_word(&inner, &format!("g.v_{}", rid(n)), &format!("r_{}", rid(n)));
            if used {
                inner = code;
                own.push(format!("r_{}", rid(n)));
                now.push(format!("g.v_{}", rid(n)));
            }
        }
        (inner, own.join(", "), now.join(", "))
    }
    // the code for a page line, once everything on the line is worked out
    fn page_end(&mut self, kind: &'static str, props: &[String], words: &str, about: &str, body: &[St], ln: usize) -> R<String> {
        let inner = if PAGE_BLOCKS.contains(&kind) || !body.is_empty() { self.block(body)? } else { String::new() };
        self.ln = ln;
        if !self.js {
            return Ok(String::new());
        }
        Ok(match kind {
            "page" => format!("await $makePage({}, async () => {{\n{}}}, {});", words, inner, about),
            "tag" => format!("$open(\"tag\", {{ {} }});\n{}$close();", props.join(", "), inner),
            "set" => format!("$attr({}, {});", props[1], ln),
            "head" => format!("$head({});", words),
            "style" => String::new(),
            "tagline" if inner.is_empty() => format!("$ui(\"tag\", {{ {} }});", props.join(", ")),
            "button" | "tagline" | "on" | "every" => {
                let (inner, own, now) = self.keep(inner, body);
                let run = format!("(({own}) => async () => {{\n{}}})({now})", inner);
                match kind {
                    "on" => format!("$on({}, {}, {});", words, run, ln),
                    k => format!("$ui({:?}, {{ {}, run: {} }});", if k == "button" || k == "every" { k } else { "tag" }, props.join(", "), run),
                }
            }
            "popup" => format!("$open(\"popup\", {{ {} }});\nif ($popTop()) {{\n{}}}\n$close();", props.join(", "), inner),
            "row" | "column" | "card" | "grid" | "fold" | "hero" | "section" | "menu" | "footer" => format!("$open({:?}, {{ {} }});\n{}$close();", kind, props.join(", "), inner),
            _ => format!("$ui({:?}, {{ {} }});", kind, props.join(", ")),
        })
    }

    fn set_var(&mut self, n: &str, v: (Ty, String)) -> R<String> {
        if self.names.iter().any(|x| x.0 == n) {
            return Err(dg(self.ln, format!("`{}` is the loop's own name for each thing, so it can't be given another value here.", n), format!("use another name, like: my_{}   or change a part of it, like: {}.score = 0", n, n)).hl(n));
        }
        if v.0 == Ty::Unit {
            return Err(dg(self.ln, format!("This doesn't give back a value, so it can't be put in `{}`.", n), "only functions that use  return  give back a value.").hl(n));
        }
        let has = self.params.iter().find(|p| p.0 == n).map_or(self.vars.get(n).copied(), |p| p.1);
        let only = |t: Ty| { let mut t = t; loop { match t { Ty::List(e) | Ty::Dict(e) if e != E::Unknown => t = elem(e), t => break t == Ty::No } } };
        if self.fin && only(v.0) && has.map_or(true, only) {
            if v.0 != Ty::No {
                return Err(dg(self.ln, format!("`{}` only ever holds `nothing`, so I can't tell what it's for.", n), "put a thing in it somewhere, or use another empty value, like \"\" or 0.").hl("nothing"));
            }
            return Err(dg(self.ln, format!("`{}` never holds a thing, only `nothing`, so I can't tell what it's for.", n), format!("put a thing in it somewhere, like: {} = player(\"Sam\", 100)", n)).hl(n));
        }
        if let Some(i) = self.params.iter().position(|p| p.0 == n) {
            let c = match self.params[i].1 {
                None => {
                    self.params[i].1 = Some(v.0);
                    let f = self.cur.clone().unwrap();
                    self.fp.get_mut(&f).unwrap()[i] = Some(v.0);
                    self.changed = true;
                    v.1
                }
                Some(pt) => match merge(pt, v.0) {
                    Some(m) => {
                        if m != pt {
                            self.params[i].1 = Some(m);
                            let f = self.cur.clone().unwrap();
                            self.fp.get_mut(&f).unwrap()[i] = Some(m);
                            self.changed = true;
                        }
                        v.1
                    }
                    None => self.fit(pt, v, n)?,
                },
            };
            return Ok(format!("l_{} = {};", rid(n), c));
        }
        let c = match self.vars.get(n) {
            None => {
                self.vars.insert(n.to_string(), v.0);
                self.changed = true;
                v.1
            }
            Some(&vt) => match merge(vt, v.0) {
                Some(m) => {
                    if m != vt {
                        self.vars.insert(n.to_string(), m);
                        self.changed = true;
                    }
                    v.1
                }
                None => self.fit(vt, v, n)?,
            },
        };
        Ok(format!("g.v_{} = {};", rid(n), c))
    }

    // story = story + "more"  adds to the end of the text that's there, instead of making a new copy every time
    fn longer(&mut self, n: &str, e: &Expr) -> R<Option<String>> {
        let (mut left, mut more) = (e, Vec::new());
        while let Expr::Bin("+", a, z) = left {
            more.push(&**z);
            left = a;
        }
        if more.is_empty() || !matches!(left, Expr::Var(x) if x == n) || self.names.iter().any(|x| x.0 == n) {
            return Ok(None);
        }
        let to = format!("{}_{}", if self.params.iter().any(|p| p.0 == n) { "l" } else { "g.v" }, rid(n));
        let (mut out, mut puts) = (String::from("{ "), String::new());
        for (k, x) in more.iter().rev().enumerate() {
            let v = self.ex(x)?;
            let Some(v) = self.need(v)? else { return Ok(None) };
            let c = self.txt(v)?;
            if c.replace("(g.", "(").contains("(g") || c.contains(", g)") || c.contains(", g,") {
                return Ok(None); // one of the program's own functions could change it halfway.  (g.v_seed  is only a look at a variable
            }
            out.push_str(&format!("let t{k} = {c}; "));
            puts.push_str(&format!("{to}.push_str(&t{k}); "));
        }
        Ok(Some(format!("{}{}}}", out, puts)))
    }
    // add x to names   /   remove x from hero.bag
    fn add_to(&mut self, e: &Expr, place: &Expr, add: bool) -> R<String> {
        let v = self.ex(e)?;
        let Some(v) = self.need(v)? else { return Ok(String::new()) };
        let pv = self.ex(place)?;
        let Some((t, lc)) = self.need(pv)? else { return Ok(String::new()) };
        let name = place_name(place);
        let first = name.split(['[', '.']).next().unwrap_or("").to_string();
        // add 50 to bill  is  bill = bill + 50      add "!" to greeting
        if t == Ty::Num || t == Ty::Text && add {
            let sum = Expr::Bin(if add { "+" } else { "-" }, b(place.clone()), b(e.clone()));
            let s = if let Expr::Var(n) = place { S::Assign(n.clone(), sum) } else { S::Put(place.clone(), sum) };
            return self.st(&St { line: self.ln, s });
        }
        match t {
            Ty::Dict(_) if add => Err(dg(self.ln, format!("`{}` is a dictionary: things go in with a key.", name), format!("like:  {} \"Sam\" = 16", name)).hl("add")),
            Ty::Dict(_) => {
                let k = self.txt(v)?;
                Ok(format!("dremove({r}{}, {r}{});", lc, k, r = self.r()))
            }
            Ty::List(le) => {
                if !add && le == E::Unknown {
                    return Ok(String::new());
                }
                let v = self.as_face(elem(le), v);
                self.into_place(place, t, &v, e)?;
                Ok(if add && self.js { format!("({}).push({});", lc, v.1) } else if add { format!("lpush({}{}, {});", self.r(), lc, v.1) } else { format!("lremove({r}{}, {r}{});", lc, v.1, r = self.r()) })
            }
            t => Err(dg(self.ln, format!("`{}` is {}, not a list.", name, tname(t)), format!("make it a list first, like:  {} = list()", name)).hl(&first)),
        }
    }
    // score = score + 1  in a program with live variables
    fn is_sum(&self, place: &Expr, from: &Expr) -> bool {
        self.js && !self.live.is_empty() && matches!(from, Expr::Bin("+" | "-", l, _) if format!("{:?}", l) == format!("{:?}", place))
    }
    // names 2 = v   /   grid[2][3] = v   /   hero.health = v   /   hero.bag[1].name = v
    fn put(&mut self, place: &Expr, v: (Ty, String), from: &Expr) -> R<String> {
        if v.0 == Ty::Unit {
            return self.unit_err();
        }
        let sum = self.is_sum(place, from);
        let ln = self.ln;
        match place {
            Expr::Index(o, i) => {
                if sum {
                    self.sums.insert("[]".into());
                }
                if let Some(p) = self.two_places(o, i)? {
                    return self.put(&p, v, from);
                }
                let iv = self.ex(i)?;
                let ov = self.ex(o)?;
                let (Some(iv), Some((t, oc))) = (self.need(iv)?, self.need(ov)?) else { return Ok(String::new()) };
                let name = place_name(o);
                if let Some(p) = self.row_part(t, o, i)? {
                    return self.put(&p, v, from);
                }
                match t {
                    Ty::Dict(e) => {
                        let k = self.txt(iv)?;
                        let v = self.as_face(elem(e), v);
                        self.into_place(o, t, &v, from)?;
                        Ok(format!("dset({}{}, {}, {});", self.r(), oc, k, v.1))
                    }
                    Ty::List(e) => {
                        let v = self.as_face(elem(e), v);
                        self.into_place(o, t, &v, from)?;
                        let iv = self.num(iv)?;
                        if self.js && twice_ok(&oc) && twice_ok(&iv) {
                            return Ok(format!("if ({oc}[{iv}] !== undefined) {oc}[{iv}] = {}; else lset({oc}, {iv}, {}, {});", v.1, v.1, ln));
                        }
                        Ok(format!("lset({}{}, {}, {}, {});", self.r(), oc, iv, v.1, ln))
                    }
                    t => Err(dg(ln, format!("`{}` is {}, not a list.", name, tname(t)), format!("make it a list first, like:  {} = list()", name)).hl(name.split(['[', '.']).next().unwrap_or(""))),
                }
            }
            Expr::Dot(o, f, _) => {
                let ov = self.ex(o)?;
                let Some((t, oc)) = self.need(ov)? else { return Ok(String::new()) };
                if matches!(t, Ty::Dict(_)) {
                    return self.put(&Expr::Index(o.clone(), b(Expr::Str(f.clone()))), v, from);
                }
                let name = place_name(o);
                let first = name.split(['[', '.']).next().unwrap_or("").to_string();
                let i = match t {
                    Ty::Thing(i) => i as usize,
                    Ty::Py => return Err(dg(ln, "Lakerek can't change a part of a Python thing yet.", "use a Python function to change it instead.").hl(&first)),
                    t => return Err(dg(ln, format!("`{}` is {}, not a thing, so it has no parts.", name, tname(t)), "make a thing first, like:  thing player has name, health").hl(&first)),
                };
                let f = f.to_lowercase();
                let (tn, parts) = self.things[i].clone();
                if sum {
                    self.sums.insert(format!("{}.f_{}", tn, rid(&f)));
                }
                let Some(k) = parts.iter().position(|p| p.eq_ignore_ascii_case(&f)) else {
                    if self.is_rec(t) {
                        return Err(dg(ln, format!("There's no `{}` in this dictionary. It has: {}", f, parts.join(", ")), format!("put it in from the start, like: {{{}: ..., {}: ...}}", parts[0], f)).hl(&f));
                    }
                    return Err(dg(ln, format!("`{}` has no part called `{}`. Its parts are: {}", tn, f, parts.join(", ")), format!("add it to the line  thing {} has ...", tn)).hl(&f));
                };
                let f = parts[k].clone();
                let got = v.0;
                let code = match self.tf[i][k] {
                    None => {
                        self.tf[i][k] = Some(v.0);
                        self.changed = true;
                        v.1
                    }
                    Some(ft) => match merge(ft, v.0) {
                        Some(m) => {
                            if m != ft {
                                self.tf[i][k] = Some(m);
                                self.changed = true;
                            }
                            v.1
                        }
                        None => self.fit(ft, v, &format!("{}.{}", name, f))?,
                    },
                };
                self.settle(from, got, self.tf[i][k].unwrap())?;
                Ok(if self.js {
                    format!("thf({}, {}).f_{} = {};", oc, ln, rid(&f), code)
                } else {
                    format!("{{ let v = {}; {}.get_mut({}).f_{} = v; }}", code, oc, ln, rid(&f))
                })
            }
            _ => self.e("This can't be changed.", "only a variable, a part of a thing or a spot in a list can be changed."),
        }
    }

    fn st(&mut self, st: &St) -> R<String> {
        match &st.s {
            S::Assign(n, e) => {
                if self.is_sum(&Expr::Var(n.clone()), e) {
                    self.sums.insert(format!("v:v_{}", rid(n)));
                }
                let v = self.ex(e)?;
                let Some(v) = self.need(v)? else { return Ok(String::new()) };
                let got = v.0;
                let code = self.set_var(n, v)?;
                let now = match self.params.iter().find(|p| p.0 == *n) { Some(p) => p.1, None => self.vars.get(n).copied() };
                if let Some(now) = now {
                    self.settle(e, got, now)?;
                }
                if self.fin && !self.js && now == Some(Ty::Text) {
                    if let Some(quick) = self.longer(n, e)? {
                        return Ok(quick);
                    }
                }
                Ok(code)
            }
            S::Live(n, e) => {
                let code = self.st(&St { line: st.line, s: S::Assign(n.clone(), e.clone()) })?;
                if let Some(t @ Ty::Py) = self.vars.get(n) {
                    return self.e(format!("`{}` is {}, and those can't be {}.", n, tname(*t), if self.saved.contains(n) { "saved" } else { "sent to other people" }), "use numbers, text, lists, dictionaries or your own things.");
                }
                if self.saved.contains(n) {
                    if let (true, Some(t @ (Ty::List(E::Unknown) | Ty::Dict(E::Unknown)))) = (self.fin, self.vars.get(n)) {
                        let list = matches!(t, Ty::List(_));
                        return self.e(format!("Nothing is ever put in `{}` here, so I can't tell what was saved in it.", n), if list { format!("add something to it somewhere, or say which of your things it holds, like: saved {} = read_things(cake, \"\")", n) } else { format!("put something in it somewhere, like: {}[\"Sam\"] = 5", n) });
                    }
                    if TEST_MODE.load(std::sync::atomic::Ordering::Relaxed) {
                        return Ok(code); // a test always starts from the first value
                    }
                    let t = self.vars.get(n).copied().unwrap_or(Ty::Num);
                    return Ok(if self.js { format!("{}\n$saved({:?}, \"v_{}\", {});", code, n, rid(n), cloud::kind_of(t)) } else { format!("{}\nkept({:?}, &mut g.v_{}, {});", code, n, rid(n), st.line) });
                }
                Ok(if self.js { format!("await $liveInit(\"v_{}\", async () => {{ {} }});", rid(n), code) } else { code })
            }
            S::Leave(x, l) => {
                let (xv, lv) = (self.ex(x)?, self.ex(l)?);
                let (Some(xv), Some(lv)) = (self.need(xv)?, self.need(lv)?) else { return Ok(String::new()) };
                if !matches!(lv.0, Ty::List(_)) {
                    return self.e(format!("`when i leave` takes something out of a list, but this is {}.", tname(lv.0)), "like: remove me from players when i leave");
                }
                self.into_place(l, lv.0, &xv, x)?;
                Ok(if self.js { format!("$liveLeave({}, {});", xv.1, lv.1) } else { String::new() })
            }
            S::Name(_) | S::Span(..) => Ok(String::new()),
            S::SortBy(l, key, down) => {
                let lv = self.ex(l)?;
                let Some(lv) = self.need(lv)? else { return Ok(String::new()) };
                match lv.0 {
                    Ty::List(E::Unknown) => return Ok(String::new()),
                    Ty::List(_) => {}
                    t => return self.e(format!("`sort` works on a list, but this is {}.", tname(t)), "like: sort players by item.score"),
                }
                let kv = self.ex(&Expr::Each(false, b(l.clone()), b(key.clone())))?;
                let Some(kv) = self.need(kv)? else { return Ok(String::new()) };
                if !matches!(kv.0, Ty::List(E::Num | E::Text | E::Bool)) {
                    return self.e("Sorting needs a number or some text from each thing.", "like: sort players by item.score");
                }
                Ok(format!("{{ let k = {}; lsort_by({}{}, k, {}); }}", kv.1, self.r(), lv.1, down))
            }
            S::Put(place, e) => {
                let v = self.ex(e)?;
                let Some(v) = self.need(v)? else { return Ok(String::new()) };
                self.put(place, v, e)
            }
            S::Import(m, a) => {
                let first = m.split('.').next().unwrap();
                if self.js && self.fin && !self.py_mods.contains(m) {
                    self.py_mods.push(m.clone());
                }
                let code = if self.js && m.contains('.') && first.to_lowercase() == *a {
                    format!("(py_import({:?}, {}), py_import({:?}, {}))", m, self.ln, first, self.ln)
                } else if m.contains('.') && first.to_lowercase() == *a {
                    format!("{{ let _ = py_import({:?}, {}); py_import({:?}, {}) }}", m, self.ln, first, self.ln)
                } else {
                    format!("py_import({:?}, {})", m, self.ln)
                };
                self.set_var(a, (Ty::Py, code))
            }
            S::Add(e, n) => self.add_to(e, &Expr::Var(n.clone()), true),
            S::Remove(e, n) => self.add_to(e, &Expr::Var(n.clone()), false),
            S::AddAt(e, place, add) => self.add_to(e, place, *add),
            S::SetItem(n, i, e) => {
                let v = self.ex(e)?;
                let Some(v) = self.need(v)? else { return Ok(String::new()) };
                self.put(&Expr::Index(b(Expr::Var(n.clone())), b(i.clone())), v, e)
            }
            S::Do(e) => {
                let v = self.ex(e)?;
                match self.need(v)? {
                    None => Ok(String::new()),
                    Some((Ty::Unit, c)) => Ok(format!("{};", c)),
                    Some((Ty::Py, c)) if matches!(e, Expr::Dot(..)) => Ok(if self.js { format!("{};", c) } else { format!("let _ = {};", c) }),
                    // these do something even if nobody reads the answer
                    Some((_, c)) if matches!(e, Expr::Call(n, _) if ["send", "request", "command", "try_command", "try_request", "fetch", "take", "db_add", "db_run", "visit"].contains(&n.as_str()) && !self.fr.contains_key(n)) => Ok(if self.js { format!("{};", c) } else { format!("let _ = {};", c) }),
                    // your own function, that also prints or changes something
                    Some((_, c)) if match e {
                        Expr::Call(n, _) => self.acts.contains(n),
                        Expr::Dot(_, n, _) => self.acts.iter().any(|a| a.contains('.') && a.rsplit('.').next() == Some(n)),
                        _ => false,
                    } => Ok(if self.js { format!("{};", c) } else { format!("let _ = {};", c) }),
                    Some(_) => {
                        let line = self.src.get(self.ln - 1).map(|s| s.trim().to_string()).unwrap_or_default();
                        Err(dg(self.ln, "This line works something out but doesn't do anything with it.", "to show it on screen, put it inside print( ).")
                            .instead(format!("print({})", line)))
                    }
                }
            }
            S::If(arms, els) => {
                let mut s = String::new();
                for (i, (ln, c, body)) in arms.iter().enumerate() {
                    self.ln = *ln;
                    let cv = self.ex(c)?;
                    let cc = match self.need(cv)? {
                        Some(v) => Some(self.cond(v, "if")?),
                        None => None,
                    };
                    self.if_line = *ln;
                    let bc = self.block(body)?;
                    if let Some(cc) = cc {
                        let cc = if self.js { format!("({})", cc) } else { cc };
                        s.push_str(&format!("{}if {} {{\n{}}}", if i > 0 { " else " } else { "" }, cc, bc));
                    }
                }
                if let Some(e) = els {
                    self.if_line = arms.last().map_or(0, |a| a.0);
                    let ec = self.block(e)?;
                    s.push_str(&format!(" else {{\n{}}}", ec));
                }
                Ok(s)
            }
            S::Loop(cnt, body) => match cnt {
                None => {
                    // the main forever loop of a window program wipes + shows the picture by itself
                    let dbg = format!("{:?}", body);
                    let main = self.cur.is_none() && self.ldepth == 0 && self.uses_win && self.draw_marks.iter().any(|m| dbg.contains(m.as_str()));
                    let saved = self.saw_show;
                    self.saw_show = false;
                    self.ldepth += 1;
                    let bc = self.block(body);
                    self.ldepth -= 1;
                    let bc = bc?;
                    // a page shared with others is kept in step after every picture
                    let auto = main && !self.saw_show;
                    self.saw_show |= saved;
                    // `skip` still has to show the picture first
                    let bc = bc.replace(SKIP, &if auto { format!("{}{}w_frame({}); ", if self.keeping() { "keep_soon(g); " } else { "" }, if self.js { "await " } else { "" }, st.line) } else { String::new() });
                    if self.js {
                        let leaves = bc.contains("break;") || bc.contains("return");
                        return Ok(format!("while (true) {{\n{}{}{}}}", if leaves { "\u{7}" } else { "\u{6}" }, bc, if auto { format!("await w_frame({});\n", st.line) } else { String::new() }));
                    }
                    Ok(format!("loop {{\n{}{}}}", bc, if auto { format!("{}w_frame({});\n", if self.keeping() { "keep_soon(g); " } else { "" }, st.line) } else { String::new() }))
                }
                Some(Expr::Call(n, a)) if n == "span__" => {
                    let mut ends = Vec::new();
                    for x in a {
                        let v = self.ex(x)?;
                        let Some(v) = self.need(v)? else { continue };
                        ends.push(self.num(v)?);
                    }
                    self.counted += 1;
                    self.ldepth += 1;
                    let k = self.counted;
                    let mut down = false;
                    if let Some(St { s: S::Span(n, d), .. }) = body.first() {
                        self.names.push((n.clone(), k, None));
                        self.looped.insert(n.clone(), Ty::Num);
                        down = *d;
                    }
                    self.spans.push(k);
                    self.rounds.push(round_names(body));
                    let bc = self.block(body);
                    self.rounds.pop();
                    self.spans.pop();
                    self.names.pop();
                    self.ldepth -= 1;
                    self.counted -= 1;
                    let bc = bc?.replace(SKIP, "");
                    let [from, to, by] = &ends[..] else { return Ok(String::new()) };
                    let ln = st.line;
                    Ok(if self.js {
                        format!("{{ const a{k} = {from}, z{k} = {to}, s{k} = {by}, n{k} = span(a{k}, z{k}, s{k}, {down}, {ln}); for (let c{k} = 0; c{k} < n{k}; c{k}++) {{ const v{k} = span_at(a{k}, c{k}, s{k}, {down}); {JS_TICK}\n{bc}}} }}")
                    } else {
                        format!("{{ let a{k} = {from}; let z{k} = {to}; let s{k} = {by}; for i{k} in 0..span(a{k}, z{k}, s{k}, {down}, {ln}) {{ let c{k} = i{k} as f64; let v{k} = span_at(a{k}, c{k}, s{k}, {down});\n{bc}}} }}")
                    })
                }
                Some(c) => {
                    let cv = self.ex(c)?;
                    let cv = self.need(cv)?;
                    // loop over a dictionary: `item` is each key
                    let cv = match cv {
                        Some((Ty::Dict(_), dc)) => Some((Ty::List(E::Text), format!("dkeys({}{})", self.r(), dc))),
                        // loop letter in "hello"
                        Some((Ty::Text, tc)) if matches!(body.first(), Some(St { s: S::Name(_), .. })) => Some((Ty::List(E::Text), if self.js { format!("tsplit({}, \"\")", tc) } else { format!("tsplit(&{}, \"\")", tc) })),
                        other => other,
                    };
                    if cv.is_none() && !self.fin {
                        return Ok(String::new()); // what it loops over isn't worked out yet: try again next pass
                    }
                    if let Some((Ty::List(e), lc)) = &cv {
                        // loop over a list: `item` is each thing, `count` is its number
                        let (e, lc) = (*e, lc.clone());
                        if e == E::Unknown && self.fin {
                            return self.e("Nothing is ever put in this list, so there's nothing to loop over.", "add things first, like: add \"Sam\" to names");
                        }
                        if e == E::Unknown {
                            return Ok(String::new()); // what's in the list isn't worked out yet: try again next pass
                        }
                        self.counted += 1;
                        self.ldepth += 1;
                        let k = self.counted;
                        self.items.push((k, e));
                        self.over.push(c.clone());
                        if let Some(St { s: S::Name(n), .. }) = body.first() {
                            self.names.push((n.clone(), k, Some(e)));
                            self.looped.insert(n.clone(), elem(e));
                        }
                        self.rounds.push(round_names(body));
                        let bc = self.block(body);
                        if let Some(St { s: S::Name(_), .. }) = body.first() {
                            self.names.pop();
                        }
                        self.rounds.pop();
                        self.items.pop();
                        self.over.pop();
                        self.ldepth -= 1;
                        self.counted -= 1;
                        let bc = bc?.replace(SKIP, "");
                        if self.js {
                            return Ok(format!("{{ const l{k} = {lc}; for (let i{k} = 0; i{k} < l{k}.length; i{k}++) {{ const it{k} = l{k}[i{k}], c{k} = i{k}; {JS_TICK}\n{bc}}} }}"));
                        }
                        return Ok(format!(
                            "{{ let l{k} = {lc}; let mut i{k} = 0usize; loop {{ let it{k} = match l{k}.borrow().get(i{k}) {{ Some(x) => x.clone(), None => break }}; let c{k} = i{k} as f64; i{k} += 1;\n{bc}}} }}"
                        ));
                    }
                    let n = match cv {
                        Some(v) => Some(self.num(v)?),
                        None => None,
                    };
                    self.counted += 1;
                    self.ldepth += 1;
                    let k = self.counted;
                    if let Some(St { s: S::Name(n), .. }) = body.first() {
                        self.names.push((n.clone(), k, None));
                    }
                    self.rounds.push(round_names(body));
                    let bc = self.block(body);
                    if let Some(St { s: S::Name(_), .. }) = body.first() {
                        self.names.pop();
                    }
                    self.rounds.pop();
                    self.ldepth -= 1;
                    self.counted -= 1;
                    let bc = bc?.replace(SKIP, "");
                    Ok(match n {
                        Some(n) if self.js => format!("{{ const n{k} = Math.trunc({n}); for (let c{k} = 0; c{k} < n{k}; c{k}++) {{ {JS_TICK}\n{bc}}} }}"),
                        Some(n) => format!("for i{k} in 0..upto({n}) {{ let c{k} = i{k} as f64;\n{bc}}}"),
                        None => String::new(),
                    })
                }
            },
            S::Break(c) => match c {
                None => Ok(self.jump(2)),
                Some(c) => {
                    let v = self.ex(c)?;
                    match self.need(v)? {
                        None => Ok(String::new()),
                        Some(v) => Ok(format!("if ({}) {{ {} }}", self.cond(v, "loopend if")?, self.jump(2))),
                    }
                }
            },
            S::Skip(c) => match c {
                None => Ok(self.jump(3)),
                Some(c) => {
                    let v = self.ex(c)?;
                    match self.need(v)? {
                        None => Ok(String::new()),
                        Some(v) => Ok(format!("if ({}) {{ {} }}", self.cond(v, "skip if")?, self.jump(3))),
                    }
                }
            },
            S::SetField(n, f, e) => {
                let v = self.ex(e)?;
                let Some(v) = self.need(v)? else { return Ok(String::new()) };
                self.put(&Expr::Dot(b(Expr::Var(n.clone())), f.clone(), None), v, e)
            }
            S::Try(body, fail) => {
                self.tried += 1;
                let id = self.tried;
                self.tries.push((id, self.ldepth, [false; 4]));
                let bc = self.block(body);
                let (_, _, out) = self.tries.pop().unwrap();
                let bc = bc?;
                let ln = self.ln;
                let set = self.set_var("problem", (Ty::Text, if self.js { "problemText($e)".into() } else { "take_problem()".into() }))?;
                let fc = self.block(fail)?;
                self.ln = ln;
                Ok(if self.js {
                    format!("{{ const $d = $cs.length;\ntry {{\n{}}} catch ($e) {{\nif ($e === $HALT) throw $e;\n$cs.length = $d;\n{}\n{}}} }}", bc, set, fc)
                } else if out.contains(&true) {
                    // return, loopend and skip leave the closure with a number that says where to go next
                    let kind = self.cur.as_ref().and_then(|f| self.fr[f]).filter(|t| *t != Ty::Unit);
                    let keep = kind.map_or(String::new(), |t| format!("let mut rv{}: Option<{}> = None;\n", id, rty(t)));
                    let back = if out[1] { let c = kind.map(|_| format!("rv{}.take().unwrap()", id)); format!("Ok(1) => {{ {} }}\n", self.give_back(c)) } else { String::new() };
                    let leave = if out[2] { format!("Ok(2) => {{ {} }}\n", self.jump(2)) } else { String::new() };
                    let next = if out[3] { format!("Ok(3) => {{ {} }}\n", self.jump(3)) } else { String::new() };
                    format!(
                        "{{ {keep}TRY_DEPTH.with(|d| d.set(d.get() + 1));\nlet r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> u8 {{\n{bc}0 }}));\nTRY_DEPTH.with(|d| d.set(d.get() - 1));\nmatch r {{ {back}{leave}{next}Ok(_) => {{}}\nErr(_) => {{\n{set}\n{fc}}} }} }}"
                    )
                } else {
                    format!(
                        "{{ TRY_DEPTH.with(|d| d.set(d.get() + 1));\nlet r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {{\n{}}}));\nTRY_DEPTH.with(|d| d.set(d.get() - 1));\nif r.is_err() {{\n{}\n{}}} }}",
                        bc, set, fc
                    )
                })
            }
            S::Expect(e) => {
                let v = self.ex(e)?;
                let Some((t, cond)) = self.need(v)? else { return Ok(String::new()) };
                if t != Ty::Bool {
                    return Err(dg(st.line, "`expect` needs something that is true or false.", "like: expect total(list(1, 2)) = 3").hl("expect"));
                }
                let text = self.src.get(st.line - 1).map(|l| l.trim().trim_start_matches("expect").trim().to_string()).unwrap_or_default();
                let mut msg = if self.js { format!("{:?}", format!("this isn't true: {}", text)) } else { format!("{:?}.to_string()", format!("this isn't true: {}", text)) };
                if let Expr::Bin("==", l, r) = e {
                    let (lv, rv) = (self.ex(l)?, self.ex(r)?);
                    if let (Some((lt, lc)), Some((rt, rc))) = (lv, rv) {
                        msg = if self.js {
                            let sh = |t: Ty, c: String| if t == Ty::Text { format!("JSON.stringify({})", c) } else { format!("show1({})", c) };
                            format!("\"got \" + {} + \", expected \" + {}", sh(lt, lc), sh(rt, rc))
                        } else {
                            let sh = |t: Ty, c: &str| if t == Ty::List(E::Unknown) { Some("\"[]\"".to_string()) } else if t == Ty::No { Some("\"nothing\"".to_string()) } else { self.vshow(t, c) };
                            match (sh(lt, &lc), sh(rt, &rc)) {
                                (Some(a), Some(b)) => format!("format!(\"got {{}}, expected {{}}\", {}, {})", a, b),
                                _ => msg,
                            }
                        };
                    }
                }
                Ok(if self.js { format!("if (!({})) die({}, {}, \"\");", cond, st.line, msg) } else { format!("if !({}) {{ die({}, {}, \"\"); }}", cond, st.line, msg) })
            }
            S::Needs(e) | S::Promise(e) | S::Always(e) | S::Prove(e) => {
                let word = match &st.s { S::Needs(_) => "needs", S::Promise(_) => "promise", S::Always(_) => "always", _ => "prove" };
                self.in_spec = true;
                self.in_promise = word == "promise";
                let v = self.ex(e);
                self.in_spec = false;
                self.in_promise = false;
                let Some(v) = self.need(v?)? else { return Ok(String::new()) };
                if v.0 != Ty::Bool {
                    return Err(dg(self.ln, format!("`{}` needs something that is true or false, but this is {}.", word, tname(v.0)), format!("like: {} n > 0", word)).hl(word));
                }
                // in the main program it's also checked while running, in case a decimal got rounded
                if word == "prove" && self.cur.is_none() {
                    let m = "\"This is true in exact maths, but rounding (or a value that isn't a normal number) broke it here.\"";
                    return Ok(if self.js { format!("if (!({})) die({}, {}, \"\");", v.1, self.ln, m) } else { format!("if !({}) {{ die({}, {}.to_string(), \"\"); }}", v.1, self.ln, m) });
                }
                Ok(String::new())
            }
            S::Shrinks(e) => {
                let v = self.ex(e)?;
                if let Some(v) = self.need(v)? {
                    if v.0 != Ty::Num {
                        return Err(dg(self.ln, format!("`shrinks` needs a number, but this is {}.", tname(v.0)), "like: shrinks n - i").hl("shrinks"));
                    }
                }
                Ok(String::new())
            }
            S::Ui(u, body) => self.page_code(u, body),
            S::WaitAll => Ok(if self.js { "await $waitJobs();".to_string() } else { "wait_jobs(g);".to_string() }),
            S::Start(e) => {
                let bad = || dg(st.line, "`start` runs one of your own functions in the background.", "start a function you made, like: start download \"a.txt\"").hl("start");
                let ok = match e {
                    Expr::Call(n, _) => self.fnames.contains_key(n.as_str()) && !self.things.iter().any(|t| t.0 == *n),
                    Expr::Dot(..) => true,
                    _ => false,
                };
                if !ok {
                    return Err(bad());
                }
                let v = self.ex(e)?;
                let Some((_, code)) = self.need(v)? else {
                    return Ok(String::new());
                };
                if self.js {
                    let Some(call) = code.strip_prefix("(").and_then(|c| c.strip_suffix(')')) else { return Err(bad()) };
                    return Ok(format!("$job({});", call));
                }
                // { let a0 = ...; f_x(g, a0) }  ->  work out the inputs here, run f_x in the background
                let Some(i) = code.rfind("Cs::at(").and_then(|p| code[p..].find("); ").map(|q| p + q + 3)) else { return Err(bad()) };
                let call = code[i..].trim_end().trim_end_matches('}').trim_end();
                Ok(format!("{}spawn_job(g, move |g: &mut G| {{ let _ = {}; }}); }}", &code[..i], call))
            }
            S::Pause => Ok(if self.js {
                format!("await dbg_pause({}, {});", self.ln, self.locals_code())
            } else {
                format!("dbg_pause({}, g, {});", self.ln, self.locals_code())
            }),
            S::Return(e) => {
                let f = self.cur.clone().unwrap();
                match e {
                    None => {
                        if self.fr[&f] != Some(Ty::Unit) {
                            return Err(dg(self.ln, "This function gives back a value somewhere else, so this `return` needs one too.", "like: return 0").hl("return"));
                        }
                        Ok(self.give_back(None))
                    }
                    Some(e) => {
                        let v = self.ex(e)?;
                        let Some((t, c)) = self.need(v)? else { return Ok(String::new()) };
                        if t == Ty::Unit {
                            return self.unit_err();
                        }
                        let (t, c) = match self.fr[&f] { Some(w) if !self.faces.is_empty() => self.as_face(w, (t, c)), _ => (t, c) };
                        // def hello(): ... return None
                        if t == Ty::No && self.fin && self.fr[&f] == Some(Ty::No) {
                            return Err(dg(self.ln, format!("`{}` only ever gives back `nothing`, so it doesn't need to say so.", f), "leave the word out.").hl("nothing").swap(""));
                        }
                        match self.fr[&f] {
                            None => {
                                self.fr.insert(f, Some(t));
                                self.changed = true;
                            }
                            Some(rt) if merge(rt, t).is_some() => {
                                let m = merge(rt, t).unwrap();
                                if m != rt {
                                    self.fr.insert(f, Some(m));
                                    self.changed = true;
                                }
                                self.settle(e, t, m)?;
                            }
                            Some(rt) => {
                                if t == Ty::No {
                                    return Err(self.no_way(rt));
                                }
                                if self.said.contains(&f) {
                                    return Err(dg(self.ln, format!("This function says it gives {}, but here it gives back {}.", self.kind_name(rt), self.kind_name(t)), format!("give back {} here, or change what it says after `gives`.", self.kind_name(rt))).hl("return"));
                                }
                                return Err(dg(self.ln, format!("This function gives back {} somewhere else, but {} here.", tname(rt), tname(t)), format!("give back {} here too.", tname(rt))).hl("return"))
                            }
                        }
                        Ok(self.give_back(Some(c)))
                    }
                }
            }
        }
    }
    // loopend (2) and skip (3). Inside a `try`, an exe has to step out of the try first
    fn jump(&mut self, what: usize) -> String {
        if !self.js {
            if let Some(t) = self.tries.last_mut().filter(|t| t.1 == self.ldepth) {
                t.2[what] = true;
                return format!("return {};", what);
            }
        }
        if what == 2 { "break;".to_string() } else { format!("{}continue;", SKIP) }
    }
    fn give_back(&mut self, c: Option<String>) -> String {
        if !self.js {
            if let Some(t) = self.tries.last_mut() {
                t.2[1] = true;
                return match c { Some(c) => format!("{{ rv{} = Some({}); return 1; }}", t.0, c), None => "return 1;".to_string() };
            }
        }
        match c { Some(c) => format!("return {};", c), None => "return;".to_string() }
    }
}

fn has_value_return(b: &[St]) -> bool {
    b.iter().any(|st| match &st.s {
        S::Return(Some(_)) => true,
        S::If(arms, els) => arms.iter().any(|a| has_value_return(&a.2)) || els.as_ref().map_or(false, |e| has_value_return(e)),
        S::Loop(_, body) => has_value_return(body),
        S::Try(a, c) => has_value_return(a) || has_value_return(c),
        _ => false,
    })
}

fn max_line(b: &[St]) -> usize {
    b.iter()
        .map(|st| match &st.s {
            S::If(arms, els) => arms.iter().map(|a| max_line(&a.2)).chain(els.iter().map(|e| max_line(e))).max().unwrap_or(0).max(st.line),
            S::Loop(_, body) | S::Ui(_, body) => max_line(body).max(st.line),
            S::Try(a, c) => max_line(a).max(max_line(c)).max(st.line),
            _ => st.line,
        })
        .max()
        .unwrap_or(0)
}

fn find_start(b: &[St]) -> Option<usize> {
    b.iter().find_map(|st| match &st.s {
        S::Start(_) => Some(st.line),
        S::If(arms, els) => arms.iter().find_map(|a| find_start(&a.2)).or_else(|| els.as_ref().and_then(|e| find_start(e))),
        S::Loop(_, body) | S::Ui(_, body) => find_start(body),
        S::Try(a, c) => find_start(a).or_else(|| find_start(c)),
        _ => None,
    })
}

fn find_prove(b: &[St]) -> bool {
    let mut y = false;
    prove::walk_b(b, &mut |st| y |= matches!(st.s, S::Prove(_)), &mut |_, _| {});
    y
}

// A function that makes promises gets proved even if nothing calls it yet. Nothing says what kind
// of value its inputs hold then, so look at how it uses them.
fn guess_kinds(c: &mut C, defs: &[Func]) {
    let mut kinds: Vec<(String, usize, Ty)> = Vec::new();
    for f in defs.iter().filter(|f| c.contracts.contains(&f.name)) {
        for (i, p) in f.params.iter().enumerate() {
            if c.fp[&f.name][i].is_some() {
                continue;
            }
            let is = |e: &Expr| matches!(e, Expr::Var(n) if n == p);
            let text = |e: &Expr| matches!(e, Expr::Str(_));
            let (mut list, mut txt, mut yes, mut thing, mut items_txt) = (false, false, false, None, false);
            if p == "me" {
                thing = f.name.split('.').next().and_then(|t| c.things.iter().position(|x| x.0 == t));
            }
            let from_call = std::cell::Cell::new(None);
            let (cl, cy, ct) = (std::cell::Cell::new(false), std::cell::Cell::new(false), std::cell::Cell::new(false));
            prove::walk_b(
                &f.body,
                &mut |st| match &st.s {
                    S::Add(_, n) | S::Remove(_, n) | S::SetItem(n, _, _) if n == p => cl.set(true),
                    S::Loop(Some(e), b) if is(e) => {
                        let d = format!("{:?}", b);
                        if d.contains("Var(\"item\")") {
                            cl.set(true);
                        }
                    }
                    S::If(arms, _) if arms.iter().any(|a| is(&a.1)) => cy.set(true),
                    S::SetField(n, part, _) if n == p => {
                        if let Some(k) = c.things.iter().position(|t| t.1.contains(part)) {
                            from_call.set(Some(Ty::Thing(k as u8)));
                        }
                    }
                    _ => {}
                },
                &mut |e, _| match e {
                    Expr::Index(a, _) if is(a) => cl.set(true),
                    Expr::Quant(_, a, b) if is(a) && prove::show_expr(b).contains("item") => cl.set(true),
                    Expr::Call(n, a) if a.first().map_or(false, |x| is(x)) && ["length", "sort", "reverse", "part", "pick", "find", "join"].contains(&n.as_str()) => cl.set(true),
                    Expr::Bin("==" | "!=" | "+", a, b) if (is(a) && text(b)) || (is(b) && text(a)) => ct.set(true),
                    Expr::Bin("has", a, _) if is(a) => cl.set(true),
                    Expr::Bin("and" | "or", a, b) if is(a) || is(b) => cy.set(true),
                    Expr::Not(a) if is(a) => cy.set(true),
                    Expr::Bin("==" | "!=", a, b) if matches!((&**a, &**b), (Expr::Var(_) | Expr::Index(..), Expr::Str(_))) => {
                        if matches!(&**a, Expr::Var(n) if n == "item") || matches!(&**a, Expr::Index(o, _) if is(o)) {
                            items_txt = true;
                        }
                    }
                    Expr::Dot(o, part, _) if is(o) => {
                        let low = part.to_lowercase();
                        if let Some(k) = c.things.iter().position(|t| t.1.contains(&low)) {
                            thing.get_or_insert(k);
                        }
                    }
                    Expr::Call(n, a) => {
                        if let (Some(k), Some(tys)) = (a.iter().position(|x| is(x)), c.fp.get(n)) {
                            if let Some(t) = tys.get(k).copied().flatten() {
                                from_call.set(Some(t));
                            }
                        }
                    }
                    _ => {}
                },
            );
            list |= cl.get();
            yes |= cy.get();
            txt |= ct.get();
            let t = if let Some(k) = thing {
                Ty::Thing(k as u8)
            } else if let Some(t) = from_call.get() {
                t
            } else if txt {
                Ty::Text
            } else if list {
                Ty::List(if items_txt { E::Text } else { E::Num })
            } else if yes {
                Ty::Bool
            } else {
                Ty::Num
            };
            kinds.push((f.name.clone(), i, t));
        }
    }
    for (f, i, t) in kinds {
        c.fp.get_mut(&f).unwrap()[i] = Some(t);
        c.changed = true;
        if let Ty::Thing(k) = t {
            for p in c.tf[k as usize].iter_mut() {
                p.get_or_insert(Ty::Num);
            }
        }
    }
}

fn has_import(b: &[St]) -> bool {
    b.iter().any(|st| match &st.s {
        S::Import(..) => true,
        S::If(arms, els) => arms.iter().any(|a| has_import(&a.2)) || els.as_ref().map_or(false, |e| has_import(e)),
        S::Loop(_, body) | S::Ui(_, body) => has_import(body),
        S::Try(a, c) => has_import(a) || has_import(c),
        _ => false,
    })
}

// `endif` was that block's end, so the block isn't open
fn ended(out: &mut Vec<Diag>) {
    let ends: Vec<String> = out.iter().filter_map(|d| d.instead.as_ref()).filter(|l| l.trim().starts_with("end ")).map(|l| format!("This `{}` never ends.", l.trim()[4..].trim())).collect();
    out.retain(|d| !ends.contains(&d.msg));
}
// print(total)  above  total = 5
fn too_early(top: &[St], defs: &[Func]) -> R<()> {
    let mut seen = HashSet::new();
    defs.iter().for_each(|f| collect_assigned(&f.body, &mut seen, &f.params));
    let of = |b: &[St]| {
        let mut s = HashSet::new();
        collect_assigned(b, &mut s, &[]);
        s
    };
    for (k, st) in top.iter().enumerate() {
        let es: Vec<&Expr> = match &st.s {
            S::Assign(_, e) | S::Do(e) | S::Add(e, _) | S::Remove(e, _) | S::SetField(_, _, e) => vec![e],
            S::If(arms, _) => arms.iter().take(1).map(|a| &a.1).collect(),
            _ => vec![],
        };
        for e in es {
            let mut names = Vec::new();
            prove::walk(e, &mut |x| if let Expr::Var(n) = x { names.push(n.clone()) });
            for n in names.into_iter().filter(|n| !seen.contains(n) && !matches!(n.as_str(), "count" | "item" | "me" | "problem" | "result")) {
                if let Some(at) = top[k..].iter().find(|s| of(std::slice::from_ref(s)).contains(&n)).map(|s| s.line).filter(|l| *l >= st.line) {
                    return Err(if at == st.line {
                        dg(st.line, format!("`{}` has no value yet when this line needs it.", n), format!("give it a first value on a line above, like:  {} = 0", n)).hl(&n)
                    } else {
                        dg(st.line, format!("`{}` is used here, but it only gets its value on line {}.", n, at), format!("move line {} above this one.", at)).hl(&n)
                    });
                }
            }
        }
        seen.extend(of(std::slice::from_ref(st)));
    }
    Ok(())
}
// the words of a text that's written right there in the program
fn plain_text(code: &str) -> Option<String> {
    let c = code.strip_prefix("String::from(").and_then(|c| c.strip_suffix(')')).unwrap_or(code);
    let c = c.strip_prefix('"')?.strip_suffix('"')?;
    (!c.contains(['"', '\\'])).then(|| c.to_string())
}
// button "Add", n += 1    in a program with no page
fn no_page(t: &[Tok], ln: usize) -> Option<Diag> {
    let w = t.first()?.id()?;
    let on = !page_on() && (PAGE_BLOCKS.contains(&w) || PAGE_WORDS.contains(&w)) && (t.len() > 1 || ["row", "card", "column", "page"].contains(&w)) && !t.get(1).map_or(false, |x| matches!(x, Tok::Sym(_)) && !x.is("(") && !x.is("["));
    (on && builtin(w).is_none()).then(|| dg(ln, format!("`{}` goes on a page, and this program has no page yet.", w), "put  page \"My page\"  on a line above it, and  end page  at the bottom.").hl(w))
}
fn collect_assigned(b: &[St], out: &mut HashSet<String>, params: &[String]) {
    for st in b {
        match &st.s {
            S::Assign(n, _) | S::Live(n, _) | S::Import(_, n) if !params.contains(n) => {
                out.insert(n.clone());
            }
            S::If(arms, els) => {
                for a in arms {
                    collect_assigned(&a.2, out, params);
                }
                if let Some(e) = els {
                    collect_assigned(e, out, params);
                }
            }
            S::Loop(_, body) => collect_assigned(body, out, params),
            S::Ui(u, body) => {
                if let Some(n) = u.bind.as_ref().filter(|n| !params.contains(n)) {
                    out.insert(n.clone());
                }
                collect_assigned(body, out, params);
            }
            S::Try(a, c) => {
                out.insert("problem".to_string());
                collect_assigned(a, out, params);
                collect_assigned(c, out, params);
            }
            _ => {}
        }
    }
}

// the functions that print, save, or change something other than their own variables.
// Calling one of these without using its answer makes sense
fn acting(defs: &[Func], shared: &HashSet<String>) -> HashSet<String> {
    let mut out: HashSet<String> = HashSet::new();
    let words = ["ask", "wait", "send", "request", "command", "fetch", "take", "fail", "print", "save", "ask_number", "ask_yes", "pick_one"];
    loop {
        let before = out.len();
        for f in defs {
            let mut acts = false;
            let calls = |e: &Expr, acts: &mut bool| match e {
                Expr::Call(n, _) => *acts |= out.contains(n) || words.contains(&plain(n).as_ref()),
                Expr::Dot(_, n, _) => *acts |= out.iter().any(|o| o.rsplit('.').next() == Some(n) && o.contains('.')),
                _ => {}
            };
            let mut more = false;
            prove::walk_b(&f.body, &mut |s| acts |= match &s.s {
                S::Assign(n, _) => shared.contains(n) && !f.params.contains(n),
                S::Do(_) | S::If(..) | S::Loop(..) | S::Break(_) | S::Skip(_) | S::Return(_) | S::Span(..) | S::Name(_) | S::Try(..) | S::Import(..) => false,
                // a list made in the function itself is its own business
                S::Add(_, n) | S::Remove(_, n) | S::SetItem(n, ..) => !f.locals.contains(n),
                S::Needs(_) | S::Promise(_) | S::Always(_) | S::Prove(_) | S::Shrinks(_) => false,
                S::SortBy(Expr::Var(n), ..) => !f.locals.contains(n),
                _ => true,
            }, &mut |e, _| calls(e, &mut more));
            if let Some(e) = &f.one {
                prove::walk(e, &mut |e| calls(e, &mut more));
            }
            if acts || more {
                out.insert(f.name.clone());
            }
        }
        if out.len() == before {
            return out;
        }
    }
}
// the variables a loop sets anew every round. What a button does when it's clicked later doesn't count
fn round_names(b: &[St]) -> Vec<String> {
    let mut out = Vec::new();
    for st in b {
        match &st.s {
            S::Assign(n, _) => out.push(n.clone()),
            S::If(arms, els) => {
                arms.iter().for_each(|a| out.extend(round_names(&a.2)));
                out.extend(els.iter().flat_map(|e| round_names(e)));
            }
            S::Loop(_, b) => out.extend(round_names(b)),
            S::Ui(u, b) if !matches!(u.kind, "on" | "button" | "tagline" | "every") => out.extend(round_names(b)),
            S::Try(a, c) => {
                out.extend(round_names(a));
                out.extend(round_names(c));
            }
            _ => {}
        }
    }
    out
}
// changes a whole word in code, and says if it was there
fn swap_word(code: &str, old: &str, new: &str) -> (String, bool) {
    let (mut out, mut rest, mut used) = (String::new(), code, false);
    while let Some(i) = rest.find(old) {
        let after = &rest[i + old.len()..];
        out.push_str(&rest[..i]);
        if after.chars().next().map_or(false, |c| c.is_alphanumeric() || c == '_') {
            out.push_str(old);
        } else {
            out.push_str(new);
            used = true;
        }
        rest = after;
    }
    out.push_str(rest);
    (out, used)
}

// Turns a whole program into Rust code. Gives back (code, uses_python).
fn compile(src: &str) -> R<(String, bool)> {
    compile_to(src, false)
}

fn jdefault(t: Ty) -> &'static str {
    match t {
        Ty::Num => "0",
        Ty::Text => "\"\"",
        Ty::Bool => "false",
        Ty::Unit => "undefined",
        Ty::Py => "null",
        Ty::List(_) => "[]",
        Ty::Dict(_) => "new Map()",
        Ty::Thing(_) | Ty::No => "null",
    }
}

// text = "hello"   number = 5   line = "a,b"    A variable can have the name of a built-in word that takes inputs.
// The word itself is the one with a ( after it, or with its input:   text(5)   round 2.7
fn own_names(lines: &mut [(usize, Vec<Tok>)]) {
    own_things(lines);
    own_vars(lines);
}
// thing item has name, price     thing line has what, qty       A thing can have the name of a built-in word too:
// from then on  item("Mug", 350)  makes one, and  item  on its own is still the loop's
fn own_things(lines: &mut [(usize, Vec<Tok>)]) {
    let made: HashSet<String> = lines.iter().filter(|(_, t)| t.len() > 2 && t[0].id() == Some("thing")).filter_map(|(_, t)| t[1].id().map(|n| n.to_lowercase()))
        .filter(|n| matches!(n.as_str(), "item" | "count") || one_builtin(n).is_some() && !soft_word(n) && !KEYWORDS.contains(&n.as_str()) && !matches!(n.as_str(), "print" | "ask" | "text" | "number" | "list" | "dictionary" | "quit" | "wait")).collect();
    if made.is_empty() {
        return;
    }
    let name = |n: &str| made.contains(&n.to_lowercase()).then(|| format!("{}{}1b", n.to_lowercase(), MARK));
    for (_, t) in lines.iter_mut() {
        let head = match t.first().and_then(|x| x.id()) { Some("thing") => true, Some("function") => t.get(2).map_or(false, |x| x.is(".")), _ => false };
        if head {
            if let Some(n) = t.get(1).and_then(|x| x.id()).and_then(name) {
                t[1] = Tok::Id(n);
            }
        }
        // when post "/items" item new
        if t.first().and_then(|x| x.id()) == Some("when") {
            for k in 3..t.len().saturating_sub(1) {
                if let (Some(n), Some(_)) = (t[k].id().and_then(name), t[k + 1].id()) {
                    t[k] = Tok::Id(n);
                }
            }
        }
        swap_words(t, &mut |n, open| if open { name(n) } else { None });
    }
}
fn own_vars(lines: &mut [(usize, Vec<Tok>)]) {
    let can = |n: &str| one_builtin(n).is_some() && !soft_word(n) && !KEYWORDS.contains(&n) && !COLOURS.contains(&n) && !matches!(n, "print" | "ask" | "wait" | "quit" | "only" | "each" | "every" | "some" | "show" | "result" | "problem");
    let mut own: HashSet<String> = HashSet::new();
    for (_, t) in lines.iter() {
        let w = |k: usize| t.get(k).and_then(|x| x.id());
        let mut add = |x: &Tok| if let Some(n) = x.id().map(|n| n.to_lowercase()).filter(|n| can(n)) {
            own.insert(n);
        };
        match w(0) {
            Some("input" | "checkbox" | "slider" | "choose" | "tabs" | "robot_check" | "field" | "textbox" | "date" | "photo" | "popup" | "rate") if page_on() && t.len() > 1 && !t[1].is("=") => add(&t[1]),
            Some("function") => {
                let from = if t.get(2).map_or(false, |x| x.is(".")) { 4 } else { 2 };
                t.iter().skip(from).take_while(|x| !x.is("=")).for_each(add);
            }
            Some("thing" | "if" | "else" | "test" | "when" | "print" | "import") => {}
            Some("fixed" | "live" | "saved") if t.get(2).map_or(false, |x| x.is("=")) => add(&t[1]),
            Some("loop") => t.iter().skip(1).take_while(|x| !matches!(x.id(), Some("in" | "from"))).filter(|_| t.iter().any(|x| matches!(x.id(), Some("in" | "from")))).for_each(add),
            _ if t.get(1).map_or(false, |x| x.is("=")) => add(&t[0]),
            // first, last = split(name, " ")
            _ => if let Some(e) = t.iter().position(|x| x.is("=")) {
                if e % 2 == 1 && t[..e].iter().enumerate().all(|(i, x)| if i % 2 == 1 { x.is(",") } else { x.id().is_some() }) {
                    t[..e].iter().step_by(2).for_each(add);
                }
            },
        }
    }
    if own.is_empty() {
        return;
    }
    let joins = |w: &str| KEYWORDS.contains(&w) && !matches!(w, "yes" | "no" | "true" | "false" | "not") || matches!(w, "to" | "from" | "in" | "by" | "then" | "between" | "starts" | "ends" | "contains" | "where" | "of" | "unless" | "until");
    for (_, t) in lines.iter_mut() {
        if t.first().and_then(|x| x.id()) == Some("thing") {
            continue;
        }
        for i in 0..t.len() {
            let after = i > 0 && t[i - 1].is(".");
            let called = match t.get(i + 1) {
                Some(Tok::Id(w)) => !joins(w),
                Some(Tok::Num(_) | Tok::Str(_) | Tok::Tpl(_)) => true,
                Some(x) => x.is("("),
                None => false,
            };
            match &mut t[i] {
                Tok::Id(n) if !after && !called && own.contains(&n.to_lowercase()) => *n = format!("{}{}0b", n.to_lowercase(), MARK),
                x @ Tok::Tpl(_) => swap_words(std::slice::from_mut(x), &mut |n, open| (!open && own.contains(n)).then(|| format!("{}{}0b", n, MARK))),
                _ => {}
            }
        }
        // input text "Your words"
        if page_on() && t.len() > 1 && matches!(t[0].id(), Some("input" | "checkbox" | "slider" | "choose" | "tabs" | "robot_check" | "field" | "textbox" | "date" | "photo" | "popup" | "rate")) {
            if let Tok::Id(n) = &mut t[1] {
                if own.contains(&n.to_lowercase()) {
                    *n = format!("{}{}0b", n.to_lowercase(), MARK);
                }
            }
        }
        // function shout text =   : an input's name can have another one after it
        let head = match t.first().and_then(|x| x.id()) { Some("function") => t.iter().position(|x| x.is("=")).unwrap_or(0), Some("loop") => t.iter().position(|x| matches!(x.id(), Some("in" | "from"))).unwrap_or(0), _ => 0 };
        for x in t.iter_mut().take(head).skip(2) {
            if let Tok::Id(n) = x {
                if own.contains(&n.to_lowercase()) {
                    *n = format!("{}{}0b", n.to_lowercase(), MARK);
                }
            }
        }
    }
}
// ages = {"Sam": 16, "Jo": 9}   is   dictionary("Sam", 16, "Jo", 9)   and it can go over many lines
fn dict_marks(lines: Vec<String>) -> Vec<String> {
    if !lines.iter().any(|l| { let c = split_comment(l).0; c.contains('{') || c.to_lowercase().contains("dictionary(") }) {
        return lines;
    }
    let all: Vec<Vec<char>> = lines.iter().map(|l| split_comment(l).0.chars().collect()).collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut open: Vec<char> = Vec::new(); // what's open:  {  (  [
    // dictionary(Sam = 16, "Jo", 9):  for each one that's open, is a name next, and did this one have a  =  ?
    let mut turn: Vec<(bool, bool)> = Vec::new();
    let equals = |c: &[char], i: usize| { let k = (i..c.len()).find(|k| !c[*k].is_whitespace()); k.map_or(false, |k| c[k] == '=' && c.get(k + 1) != Some(&'=')) };
    let mut last = '='; // the last mark before this place, over the lines
    let word = |c: &[char], mut i: usize| { while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') { i += 1; } i };
    // is there a key and a  :  here?
    let key = |c: &[char], i: usize| -> bool {
        let z = if i < c.len() && matches!(c[i], '"' | '\'') { (i + 1..c.len()).find(|k| c[*k] == c[i]).map_or(c.len(), |k| k + 1) } else { word(c, i) };
        z > i && c[z.min(c.len())..].iter().find(|x| !x.is_whitespace()) == Some(&':')
    };
    for (n, c) in all.iter().enumerate() {
        let mut o = String::new();
        let mut i = 0;
        if open.is_empty() {
            last = ' ';
        }
        while i < c.len() {
            let ch = c[i];
            if matches!(ch, '"' | '\'') && (ch == '"' || c[i + 1..].contains(&ch) && !(i > 0 && c[i - 1].is_alphanumeric())) {
                let z = text_end(c, i + 1, &[ch]).min(c.len());
                let z = (z + 1).min(c.len());
                o.extend(&c[i..z]);
                if let (Some('d'), true, true, Some(t)) = (open.last(), matches!(last, 'd' | ','), equals(c, z), turn.last_mut()) { t.1 = t.0; }
                i = z;
                last = '"';
                continue;
            }
            if ch.is_alphabetic() || ch == '_' {
                let z = word(c, i);
                let w: String = c[i..z].iter().collect();
                // {name: "Sam"}   the key is the text  name
                if open.last() == Some(&'{') && matches!(last, '{' | ',') && key(c, i) {
                    o.push_str(&format!("\"{}\"", w));
                } else if open.last() == Some(&'d') && matches!(last, 'd' | ',') && turn.last().map_or(false, |t| t.0) && equals(c, z) {
                    o.push_str(&format!("\"{}\"", w));
                    turn.last_mut().unwrap().1 = true;
                } else {
                    o.push_str(&w);
                }
                // a value comes after these. (`else {` with nothing behind it is JavaScript's, and has no dictionary)
                let value = matches!(w.as_str(), "return" | "in" | "or" | "add" | "print" | "then" | "expect" | "if" | "not" | "and" | "is" | "while" | "until" | "unless") || w == "else" && c[z..].iter().collect::<String>().trim() != "{";
                last = if value { '=' } else { 'a' };
                i = z;
                continue;
            }
            // names = list {      and the things on the lines after it
            if ch == '{' && o.trim_end().ends_with("list") && c[i + 1..].iter().all(|x| x.is_whitespace()) {
                open.push('{');
                o.push('(');
                last = '(';
                i += 1;
                continue;
            }
            if ch == '{' && (matches!(last, '=' | '(' | ',' | '[' | ':' | '+' | '<' | '{') || last == '>' && !o.trim_end().ends_with("=>")) {
                let next = c[i + 1..].iter().position(|x| !x.is_whitespace()).map(|k| i + 1 + k);
                let yes = match next {
                    Some(k) => c[k] == '}' || key(c, k),
                    None => all[n + 1..].iter().find_map(|l| l.iter().position(|x| !x.is_whitespace()).map(|k| l[k] == '}' || key(l, k))).unwrap_or(false),
                };
                if yes {
                    open.push('{');
                    o.push_str("dictionary(");
                    last = '{';
                    i += 1;
                    continue;
                }
            }
            match ch {
                '(' if { let b = o.to_lowercase(); b.ends_with("dictionary") && !b[..b.len() - 10].ends_with(|x: char| x.is_alphanumeric() || x == '_' || x == '.') && !b.trim_start().starts_with("function dictionary") } => {
                    open.push('d');
                    turn.push((true, false));
                    o.push('(');
                    last = 'd';
                    i += 1;
                    continue;
                }
                '(' | '[' => open.push(ch),
                ')' | ']' => { if open.pop() == Some('d') { turn.pop(); } }
                ',' if open.last() == Some(&'d') => if let Some(t) = turn.last_mut() { *t = (t.1 || !t.0, false); },
                ':' if open.last() == Some(&'{') => {
                    o.push(',');
                    last = ':';
                    i += 1;
                    continue;
                }
                '}' if open.last() == Some(&'{') => {
                    open.pop();
                    // the last one can have a comma after it
                    let line = if o.trim().is_empty() { out.iter_mut().rev().find(|l| !split_comment(l).0.trim().is_empty()) } else { None }.unwrap_or(&mut o);
                    let code = split_comment(line).0.trim_end().to_string();
                    if last == ',' && code.ends_with(',') {
                        *line = code[..code.len() - 1].to_string();
                    }
                    o.push(')');
                    last = ')';
                    i += 1;
                    continue;
                }
                _ => {}
            }
            if !ch.is_whitespace() {
                last = ch;
            }
            o.push(ch);
            i += 1;
        }
        let full = &lines[n];
        let code = split_comment(full).0;
        o.push_str(&full[code.len()..]);
        out.push(o);
    }
    out
}
thread_local! {
    // exact decimals   at the top of a program: 0.1 + 0.2 is 0.3 and nothing else
    static DECIMALS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
fn decimals_on() -> bool {
    DECIMALS.with(|d| d.get())
}
thread_local! {
    // every text written in the program, for  person.name  when person is a dictionary
    static SAID: std::cell::RefCell<HashSet<String>> = Default::default();
}
// Same as compile, but `js` makes JavaScript for a browser page instead of Rust.
fn used_word(lines: &[(usize, Vec<Tok>)], f: impl Fn(&str) -> bool) -> Option<(usize, String)> {
    lines.iter().find_map(|(ln, t)| t.iter().find_map(|x| x.id().filter(|w| f(w)).map(|w| (*ln, w.to_string()))))
}
fn compile_to(src: &str, js: bool) -> R<(String, bool)> {
    let (src, css) = looks::lift(src)?;
    let src = src.as_str();
    OWN_LOOKS.with(|l| *l.borrow_mut() = css);
    native::USED.with(|u| u.borrow_mut().clear());
    LIB.with(|l| *l.borrow_mut() = LibIn { from: usize::MAX, ..Default::default() });
    wide::begin();
    let mut got = compile_in(src, js);
    // a function that gets a second kind of value gets a second copy
    while matches!(&got, Err(d) if wide::again(d)) { got = compile_in(src, js); }
    if got.is_ok() && wide::some_same() {
        let once = compile_in(src, js);
        if once.is_ok() { got = once; } else { wide::begin(); got = compile_in(src, js); while matches!(&got, Err(d) if wide::again(d)) { got = compile_in(src, js); } }
    }
    got.map_err(|d| clean_diag(lib_mistake(d, src)))
}
fn compile_in(src: &str, js: bool) -> R<(String, bool)> {
    let (headless, head) = trust::head(src)?;
    let src = &headless[..];
    trust::begin();
    easy::own_words(src);
    let mut tests: Vec<(String, String, usize)> = Vec::new();
    let mut around: Vec<&str> = Vec::new();
    let raw: Vec<String> = src
        .lines()
        .enumerate()
        .map(|(i, l)| {
            let t = l.trim_start();
            let ind = &l[..l.len() - t.len()];
            if let Some(r) = t.strip_prefix("test ").map(|r| r.trim()) {
                if r.len() >= 2 && r.starts_with('"') && r.ends_with('"') {
                    let n = format!("lak_test_{}", tests.len() + 1);
                    tests.push((n.clone(), r[1..r.len() - 1].to_string(), i + 1));
                    return format!("{}function {} =", ind, n);
                }
            }
            // before each test  /  after each test
            let low = split_comment(t).0.trim().to_lowercase();
            if low == "before each test" || low == "after each test" {
                let n = if low.starts_with('b') { "lak_test_before" } else { "lak_test_after" };
                around.push(n);
                return format!("{}function {} =", ind, n);
            }
            if low == "end before" || low == "end after" { return format!("{}end function", ind); }
            if t.trim_end().eq_ignore_ascii_case("end test") {
                return format!("{}end function", ind);
            }
            l.to_string()
        })
        .collect();
    // 1. words -> tokens
    let mut lines = Vec::new();
    for (i, l) in dict_marks(long_texts(&raw)?).iter().enumerate() {
        lines.push((i + 1, lex(l, i + 1)?));
    }
    easy::join(&mut lines);
    // one that goes over many lines
    for (_, t) in lines.iter_mut() { names_in_dictionary(t); }
    DECIMALS.with(|d| d.set(false));
    for (_, t) in lines.iter_mut() {
        if t.len() == 2 && t[0].id() == Some("exact") && t[1].id() == Some("decimals") {
            DECIMALS.with(|d| d.set(true));
            t.clear();
        }
    }
    SAID.with(|s| *s.borrow_mut() = lines.iter().flat_map(|l| &l.1).filter_map(|t| match t { Tok::Str(s) => Some(s.clone()), _ => None }).collect());
    names::first(&mut lines)?;
    wide::copies(&mut lines, &raw)?;
    if let Some((ln, w)) = lines.iter().find_map(|(ln, t)| t.first().and_then(|x| x.id()).filter(|w| KEYWORDS.contains(w) && t.get(1).map_or(false, |x| x.is("="))).map(|w| (*ln, w.to_string()))) {
        return Err(dg(ln, format!("`{}` is a special Lakerek word, so it can't be a variable name.", w), format!("pick another name, like: my_{}", w)).hl(&w).swap(&format!("my_{}", w)));
    }
    let mut lines = sugar::sugar(easy::ifs(lines), &raw)?;
    // page shop_name  counts too, when there's an  end page
    let page_ends = lines.iter().any(|(_, t)| t.len() == 2 && t[0].id() == Some("end") && t[1].id() == Some("page"));
    PAGE_ON.with(|p| p.set(lines.iter().any(|(_, t)| t.first().and_then(|x| x.id()) == Some("page") && (matches!(t.get(1), None | Some(Tok::Str(_) | Tok::Tpl(_))) || page_ends && matches!(t.get(1), Some(Tok::Id(_)))))));
    own_names(&mut lines);
    names::locals(&mut lines);
    // when get "/hello/{name}"  -> a function, plus a route that calls it
    let mut routes: Vec<RouteDef> = Vec::new();
    let thing_names: HashSet<String> = lines.iter().filter(|(_, t)| t.first().and_then(|x| x.id()) == Some("thing")).filter_map(|(_, t)| t.get(1).and_then(|x| x.id()).map(String::from)).collect();
    for (ln, t) in lines.iter_mut() {
        if t.first().and_then(|x| x.id()) == Some("when") && t.len() > 1 && !t[1].is("=") && !t[1].is(".") {
            let (f, r) = route_line(*ln, t, *ln, &thing_names)?;
            let shape = |p: &str| p.split('/').map(|x| if x.starts_with('{') { "{}" } else { x }).collect::<Vec<_>>().join("/");
            if let Some(o) = routes.iter().find(|o| o.method == r.method && shape(&o.path) == shape(&r.path)) {
                return Err(dg(*ln, format!("Line {} already answers {} {}.", o.line, r.method.to_lowercase(), r.path), "change the address of one of them, or delete one.").hl(&r.path).stop());
            }
            routes.push(r);
            *t = f;
        } else if t.len() == 2 && t[0].id() == Some("end") && t[1].id() == Some("when") {
            t[1] = Tok::Id("function".into());
        }
    }
    // saved best = 0
    let own_saved = lines.iter().any(|(_, t)| t.windows(2).any(|w| w[0].id() == Some("saved") && w[1].is("=")) || (matches!(t.first().and_then(|x| x.id()), Some("function" | "loop" | "thing" | "import")) && t[1..].iter().any(|x| x.id() == Some("saved"))));
    let mut saved_at: HashMap<usize, String> = HashMap::new();
    for (ln, t) in &lines {
        if let (Some("saved"), Some(n), true, false) = (t.first().and_then(|x| x.id()), t.get(1).and_then(|x| x.id()), t.get(2).map_or(false, |x| x.is("=")), own_saved) {
            saved_at.insert(*ln, n.to_string());
        }
    }
    let mut saved: Vec<String> = saved_at.values().cloned().collect();
    saved.sort();
    saved.dedup();
    // live scores = []
    let mut live_at: HashMap<usize, String> = HashMap::new();
    for (ln, t) in &lines {
        if let (Some("live"), Some(n), true) = (t.first().and_then(|x| x.id()), t.get(1).and_then(|x| x.id()), t.get(2).map_or(false, |x| x.is("="))) {
            live_at.insert(*ln, n.to_string());
        }
    }
    let mut live: Vec<String> = live_at.values().cloned().collect();
    live.sort();
    live.dedup();
    LIVE_ON.with(|l| l.set(!live.is_empty()));
    // a newer built-in word that this program uses as its own name stays the program's
    let mut shadow: HashSet<String> = HashSet::new();
    for (_, t) in &lines {
        let mut own = |x: Option<&Tok>| {
            if let Some(n) = x.and_then(|x| x.id()) {
                shadow.insert(n.to_lowercase());
            }
        };
        match t.first().and_then(|x| x.id()) {
            // a thing's own function:  function bill.sum =   leaves the built-in sum(...) alone
            Some("function") | Some("thing") => t[1..].iter().enumerate().take_while(|x| !x.1.is("=")).filter(|x| x.0 != 2 || !t[2].is(".")).for_each(|x| own(Some(x.1))),
            Some("import") => own(t.last()),
            Some("fixed") => own(t.get(1)),
            Some("live" | "saved") if t.get(2).map_or(false, |x| x.is("=")) => own(t.get(1)),
            Some("loop") if matches!(t.get(2).and_then(|x| x.id()), Some("in" | "from")) => own(t.get(1)),
            _ if t.get(1).map_or(false, |x| x.is("=")) => own(t.first()),
            _ => {}
        }
    }
    SHADOW.with(|s| *s.borrow_mut() = shadow);
    add_lib(&mut lines, &raw)?;
    // 2. find every function and variable name first, so they can be used before they're written
    let mut funcs = HashMap::new();
    let mut known = HashSet::new();
    let mut imports = HashSet::new();
    let mut fixed: HashMap<String, usize> = HashMap::new();
    let mut things: Vec<(String, Vec<String>)> = Vec::new();
    for (ln, t) in &lines {
        let ln = *ln;
        match t.first().and_then(|x| x.id()) {
            Some("fixed") => {
                if let (Some(n), Some(e)) = (t.get(1).and_then(|x| x.id()), t.get(2)) {
                    if e.is("=") {
                        fixed.entry(n.to_string()).or_insert(ln);
                        known.insert(n.to_string());
                    }
                }
                continue;
            }
            Some("thing") => {
                // thing player has name, health
                let name = match t.get(1).and_then(|x| x.id()) {
                    Some(n) => n.to_string(),
                    None => return Err(dg(ln, "A thing needs a name.", "like: thing player has name, health").hl("thing").stop()),
                };
                if reserved(&name) || funcs.contains_key(&name) {
                    return Err(dg(ln, format!("`{}` can't be the name of a thing: it's already a word Lakerek uses.", name), format!("pick another name, like: my_{}", name)).hl(&name).stop());
                }
                if t.get(2).and_then(|x| x.id()) != Some("has") {
                    return Err(dg(ln, "Write `has` after the thing's name, then its parts.", format!("like: thing {} has name, health", name)).hl(&name).stop());
                }
                let mut parts: Vec<String> = Vec::new();
                for x in &t[3..] {
                    match x {
                        Tok::Sym(",") => {}
                        Tok::Id(f) if (!reserved(f) || matches!(f.as_str(), "start" | "end" | "check" | "pause" | "expect") || one_builtin(f).is_some() && !KEYWORDS.contains(&f.as_str()) && !proof_on()) && !parts.contains(f) => parts.push(f.clone()),
                        Tok::Id(f) if parts.contains(f) => return Err(dg(ln, format!("`{}` is written twice.", f), "give each part its own name.").hl(f).stop()),
                        other => {
                            let s = other.show();
                            return Err(dg(ln, format!("`{}` can't be the name of a part.", s), "use plain words, like: thing player has name, health").hl(&s).stop());
                        }
                    }
                }
                if parts.is_empty() {
                    return Err(dg(ln, "This thing has no parts.", format!("list them after has, like: thing {} has name, health", name)).hl("has").stop());
                }
                funcs.insert(name.clone(), parts.len());
                things.push((name, parts));
                continue;
            }
            Some("import") => {
                if let Some(i) = t.iter().position(|x| x.id().map(|s| s.to_lowercase()) == Some("as".into())) {
                    if let Some(a) = t.get(i + 1).and_then(|x| x.id()) {
                        known.insert(a.to_lowercase());
                        imports.insert(a.to_lowercase());
                    }
                } else if let Some(m) = t.get(1).and_then(|x| x.id()) {
                    known.insert(m.to_lowercase());
                    imports.insert(m.to_lowercase());
                }
                continue;
            }
            Some("function") => {}
            Some("saved") if saved_at.contains_key(&ln) => {
                let n = &saved_at[&ln];
                if reserved(n) {
                    return Err(dg(ln, format!("`{}` can't be a name: it's already a word Lakerek uses.", n), format!("pick another name, like: my_{}", n)).hl(n));
                }
                known.insert(n.clone());
                continue;
            }
            Some("live") if live_at.contains_key(&ln) => {
                known.insert(live_at[&ln].clone());
                continue;
            }
            Some("loop") if matches!(t.get(2).and_then(|x| x.id()), Some("in" | "from")) => {
                if let Some(n) = t.get(1).and_then(|x| x.id()) {
                    if reserved(n) {
                        return Err(dg(ln, format!("`{}` can't be a name: it's already a word Lakerek uses.", n), format!("pick another name, like: my_{}", n)).hl(n));
                    }
                    known.insert(n.to_string());
                }
                continue;
            }
            Some(n) => {
                if t.get(1).map_or(false, |x| x.is("=")) {
                    known.insert(n.to_string());
                }
                continue;
            }
            None => continue,
        }
        let mut name = match t.get(1).and_then(|x| x.id()) {
            Some(n) => n.to_string(),
            None => return Err(dg(ln, "A function needs a name.", "like: function greet person =").hl("function").stop()),
        };
        // function player.hit amount =   (a function inside a thing; `me` is the thing)
        let method = t.get(2).map_or(false, |x| x.is("."));
        if method {
            match t.get(3).and_then(|x| x.id()) {
                Some(m) => name = format!("{}.{}", name, m.to_lowercase()),
                None => return Err(dg(ln, "Write the function's name after the dot.", "like: function player.hit amount =").hl(".").stop()),
            }
            known.insert("me".to_string());
        }
        if !method && reserved(&name) {
            return Err(dg(ln, format!("`{}` is a special Lakerek word, so it can't be a function name.", name), format!("pick another name, like: my_{}", name))
                .hl(&name)
                .swap(&format!("my_{}", name))
                .stop());
        }
        if funcs.contains_key(&name) {
            return Err(dg(ln, format!("There's already a function called `{}`.", name), "give this one a different name.").hl(&name).stop());
        }
        let mut n = if method { 1 } else { 0 };
        let mut found = false;
        for x in &t[if method { 4 } else { 2 }..] {
            if x.is("=") {
                found = true;
                break;
            }
            match x {
                Tok::Id(p) if !reserved(p) => {
                    known.insert(p.clone());
                    n += 1
                }
                Tok::Sym(",") | Tok::Sym("(") | Tok::Sym(")") => {}
                other => {
                    let s = other.show();
                    return Err(dg(ln, format!("`{}` can't be an input name.", s), "use plain words for inputs, like: function greet person =").hl(&s).stop());
                }
            }
        }
        if !found {
            let line = raw[ln - 1].trim_end().to_string();
            return Err(dg(ln, "Put `=` after the function's name and inputs.", "like: function greet person =").instead(format!("{} =", line)).stop());
        }
        funcs.insert(name, n);
    }
    // functions from C, C++, Rust or JavaScript files
    native::FNS.with(|m| {
        for (n, f) in m.borrow().iter() {
            if !reserved(n) {
                funcs.entry(n.clone()).or_insert(f.inputs.len());
            }
        }
    });
    // 3. tokens -> tree
    let mut p = P { lines, i: 0, funcs, known, imports, defs: Vec::new(), depth: 0, loops: 0, one_line: false, in_func: false, in_page: false, timers: Vec::new(), fixed, live: live_at, saved: saved_at, things: things.iter().cloned().collect() };
    let (mut top, end) = p.block()?;
    top.splice(0..0, std::mem::take(&mut p.timers));
    match end {
        End::Eof => {}
        End::End(_, l) => return Err(dg(l, "There's an `end` here, but nothing to end.", "delete this line, or add the  loop  or  if  it belongs to above.").hl("end").stop()),
        End::Else(_, l) => return Err(stray_else(l)),
        e @ (End::Case(..) | End::Fails(_)) => return Err(stray_part(&e)),
    }
    misplaced(&top, 2)?;
    let mut defs = p.defs;
    plain::tree(&top, &defs)?;
    for f in &defs {
        if let Some((tn, _)) = f.name.split_once('.') {
            if !things.iter().any(|t| t.0 == tn) {
                return Err(dg(f.line, format!("There's no thing called `{}`.", tn), format!("make it first, like:  thing {} has name, health", tn)).hl(tn));
            }
        }
    }
    if let (Some((ln, _)), true) = (p.saved.iter().next(), proof_on()) {
        return Err(dg(*ln, "`saved` can't be used in a program with proofs: what was saved last time could be anything.", "keep the proven functions in a file of their own, and import that file.").hl("saved"));
    }
    if let (Some((ln, _)), true) = (p.live.iter().next(), proof_on()) {
        return Err(dg(*ln, "`live` can't be used in a program with proofs: other people can change it at any moment.", "keep the proven functions in a file of their own, and import that file.").hl("live"));
    }
    let p_fixed: HashSet<String> = p.fixed.keys().cloned().collect();
    let uses_py = has_import(&top) || defs.iter().any(|f| has_import(&f.body));
    let start_line = find_start(&top).or_else(|| defs.iter().find_map(|f| find_start(&f.body)));
    let tasks = start_line.is_some() || page_on(); // a click can happen while something else waits
    if let (Some(ln), true, false) = (start_line, uses_py, js) {
        return Err(dg(ln, "`start` and Python `import` can't be used in the same program yet.", "take out the Python import, or make this a browser page:  lakerek web file.lak").hl("start"));
    }
    let first_game = used_word(&p.lines, |w| (game_word(w).is_some() || w == "roundbox") && builtin(w).is_some());
    if let (Some((ln, w)), true) = (&first_game, TEST_MODE.load(std::sync::atomic::Ordering::Relaxed)) {
        return Err(dg(*ln, format!("`{}` needs a browser, so it can't be used in a test.", w), "put the parts you test in a file of their own.").hl(w));
    }
    BROWSER_ON.with(|b| b.set(first_game.is_some()));
    let uses_win = p.lines.iter().any(|(_, t)| t.iter().any(|x| x.id().map_or(false, |w| WIN_WORDS.contains(&w))));
    let uses_win = uses_win || p.lines.iter().any(|(_, t)| t.iter().any(|x| x.id().map_or(false, |w| WIN_SOFT.contains(&w) && builtin(w).is_some())));
    let uses_web = p.lines.iter().any(|(_, t)| t.iter().any(|x| x.id().map_or(false, |w| WEB_WORDS.contains(&w))));
    let used = |ws: &[&str]| p.lines.iter().find_map(|(ln, t)| t.iter().find_map(|x| match x {
        // "hi {env("NAME")}"  uses it too
        Tok::Tpl(s) if s.contains('{') => s.split('{').skip(1).map(|p| (p.split('}').next().unwrap_or(""), 0)).find_map(|(p, _)| {
            p.split(|c: char| !c.is_alphanumeric() && c != '_').find(|w| ws.contains(w) && builtin(w).is_some() && (p.contains(&format!("{}(", w)) || p.contains(&format!("{} ", w)) || p.trim_end().ends_with(w))).map(|w| (*ln, w.to_string()))
        }),
        _ => x.id().filter(|w| ws.contains(w) && builtin(w).is_some()).map(|w| (*ln, w.to_string())),
    }));
    trust::allowed(&p.lines, &head)?;
    let uses_sign = used(&work::part("sign")).is_some();
    let uses_db = used(DB_WORDS).or_else(|| used(&work::part("db"))).is_some();
    let uses_cloud = used(&work::part("cloud")).is_some();
    let uses_api = !routes.is_empty() || uses_sign || used(API_WORDS).is_some() || used(&work::part("api")).is_some();
    let uses_net = uses_api || uses_db || uses_cloud || used(&work::part("net")).is_some() || used(NET_WORDS).is_some() || used(&["keys"]).is_some() || !saved.is_empty() || library::on();
    if js {
        if cloud_on() {
            if let Some((ln, w)) = p.live.keys().min().map(|l| (*l, "live".to_string())).or_else(|| used(&["people"])) {
                return Err(dg(ln, format!("`{}` shares things from your own computer, and doesn't work in the cloud yet.", w), "share it on your wifi instead:  lakerek share file.lak").hl(&w));
            }
            if let Some((ln, w)) = used(&["quit"]) {
                return Err(dg(ln, "`quit` ends the whole program, and one in the cloud has to stay on for the next visitor.", "use  return  to finish what this visitor asked for.").hl(&w));
            }
            if let Some((ln, w)) = used(&["command", "try_command", "command_worked", "command_mistake", "try_request", "answer_code", "answer_header", "args", "read_bytes", "save_bytes", "make_folder", "is_folder", "move_file", "delete_file", "delete_folder", "file_age", "computer", "call_library"]) {
                return Err(dg(ln, format!("`{}` works with programs on a computer, and the cloud doesn't have those.", w), "leave this part out of what you put online.").hl(&w));
            }
            if let Some((ln, w)) = used(WIN_WORDS).or_else(|| used(&["wipe", "bigscreen"])) {
                return Err(dg(ln, format!("`{}` draws in a window, and the cloud doesn't have a screen.", w), "make it a page instead:  lakerek web file.lak").hl(&w));
            }
        } else if let Some((ln, w)) = routes.first().map(|r| (r.line, "when".to_string())).or_else(|| used(API_WORDS)) {
            return Err(dg(ln, format!("`{}` is a web server word. A browser page can't be a server.", w), "make the server an exe instead:  lakerek build file.lak").hl(&w));
        }
        if let Some((ln, w)) = used(&work::list().iter().map(|w| w.0).filter(|w| !(cloud_on() && *w == "sent_text")).collect::<Vec<_>>()) {
            return Err(dg(ln, format!("`{}` is for programs and servers on a computer, and {} doesn't have it yet.", w, if cloud_on() { "the cloud" } else { "a browser page" }), "build an exe instead:  lakerek build file.lak").hl(&w));
        }
        if let (false, Some((ln, w))) = (cloud_on(), used(EXE_WORDS)) {
            return Err(dg(ln, format!("A browser page isn't allowed to use `{}`, to keep people's computers safe.", w), "make an exe instead:  lakerek build file.lak").hl(&w));
        }
    }
    if cloud_on() {
        if let Some((ln, w)) = p.lines.iter().find_map(|(ln, t)| t.iter().find_map(|x| x.id().filter(|w| WEB_WORDS.contains(w) && *w != "posted").map(|w| (*ln, w.to_string())))) {
            return Err(dg(ln, format!("`{}` is the older way to make a server, and the cloud needs the newer one.", w), "use `when`, like:  when get \"/hello\"").hl(&w));
        }
    } else if js && uses_web {
        let (ln, w) = p.lines.iter().find_map(|(ln, t)| t.iter().find_map(|x| x.id().filter(|w| WEB_WORDS.contains(w)).map(|w| (*ln, w.to_string())))).unwrap();
        return Err(dg(ln, format!("`{}` is a web server word. A browser page can't be a server.", w), "make the server an exe instead:  lakerek build file.lak").hl(&w));
    }

    // 4. work out every type
    // shared variables are the ones the main program gives a value; the rest belong to their function
    let mut assigned = HashSet::new();
    collect_assigned(&top, &mut assigned, &[]);
    too_early(&top, &defs)?;
    look::python(&top, &defs)?;
    for f in defs.iter_mut() {
        let mut mine = HashSet::new();
        collect_assigned(&f.body, &mut mine, &f.params);
        let mut locals: Vec<String> = mine.into_iter().filter(|n| !assigned.contains(n)).collect();
        locals.sort();
        f.locals = locals;
    }
    // which functions only use their own inputs and variables, so `together` can run them on every core
    let mut impure: HashMap<String, String> = HashMap::new();
    let mut callees: HashMap<String, Vec<String>> = HashMap::new();
    for f in &defs {
        let end = max_line(&f.body).max(f.line);
        let mut why = None;
        let mut calls = Vec::new();
        for (_, toks) in p.lines.iter().filter(|x| x.0 >= f.line && x.0 <= end) {
            for w in work::words_in(toks) {
                if f.params.contains(&w) || f.locals.contains(&w) || w == f.name {
                    continue;
                }
                if assigned.contains(&w) || p.fixed.contains_key(&w) {
                    why.get_or_insert(format!("it uses the shared variable `{}`", w));
                } else if WIN_WORDS.contains(&w.as_str()) || WEB_WORDS.contains(&w.as_str()) || ["ask", "input", "start", "pause", "problem", "import"].contains(&w.as_str()) {
                    why.get_or_insert(format!("it uses `{}`", w));
                }
                for d in &defs {
                    if d.name != f.name && (d.name == w || d.name.ends_with(&format!(".{}", w))) {
                        calls.push(d.name.clone());
                    }
                }
            }
        }
        if let Some(y) = why {
            impure.insert(f.name.clone(), y);
        }
        callees.insert(f.name.clone(), calls);
    }
    loop {
        let mut more = Vec::new();
        for (f, cs) in &callees {
            if impure.contains_key(f) {
                continue;
            }
            if let Some(c) = cs.iter().find(|c| impure.contains_key(*c)) {
                more.push((f.clone(), format!("it uses `{}`, and {}", c, impure[c])));
            }
        }
        if more.is_empty() {
            break;
        }
        impure.extend(more);
    }
    let alone = work::alone(&p.lines, &defs, &assigned, &p_fixed, &top);
    let acts = acting(&defs, &assigned);
    let mut c = C {
        src: raw.clone(),
        vars: HashMap::new(),
        assigned,
        fp: HashMap::new(),
        fr: HashMap::new(),
        fnames: HashMap::new(),
        said: HashSet::new(),
        faces: Vec::new(),
        changed: true,
        fin: false,
        params: Vec::new(),
        cur: None,
        counted: 0,
        items: Vec::new(),
        over: Vec::new(),
        names: Vec::new(),
        spans: Vec::new(),
        tries: Vec::new(),
        tried: 0,
        live: live.clone(),
        saved: saved.clone(),
        guess: Vec::new(),
        looped: HashMap::new(),
        sums: HashSet::new(),
        rounds: Vec::new(),
        uses_win,
        saw_show: false,
        ldepth: 0,
        draw_marks: {
            // a function draws if it uses a shape, or calls another function that draws
            let mut marks: Vec<String> = ["circle", "box", "roundbox", "line", "write", "color", "cube", "ball", "block", "cone", "tube", "sparks", "triangle", "image", "image_turned", "image_frame", "game_button", "float_text"].iter().map(|n| format!("Call(\"{}\"", n)).collect();
            let texts: Vec<(String, String)> = defs.iter().map(|f| (f.name.clone(), format!("{:?}{:?}", f.body, f.one))).collect();
            loop {
                let mut grew = false;
                for (n, t) in &texts {
                    let m = format!("Call(\"{}\"", n);
                    if !marks.contains(&m) && marks.iter().any(|k| t.contains(k.as_str())) {
                        marks.push(m);
                        grew = true;
                    }
                }
                if !grew {
                    break;
                }
            }
            marks
        },
        ln: 0,
        js,
        py_mods: Vec::new(),
        // a part with a value to start from holds that kind, even when nothing makes one yet:  thing player has health = 100
        tf: things.iter().map(|t| t.1.iter().map(|p| match sugar::ready(plain(&t.0), p) {
            Some(sugar::Ready::Num(_)) => Some(Ty::Num),
            Some(sugar::Ready::Text(_)) => Some(Ty::Text),
            Some(sugar::Ready::Bool(_)) => Some(Ty::Bool),
            _ => None,
        }).collect()).collect(),
        debug: DEBUG_MODE.load(std::sync::atomic::Ordering::Relaxed) && !js,
        watch: WATCH_MODE.load(std::sync::atomic::Ordering::Relaxed) && js,
        if_line: 0,
        tasks,
        impure,
        acts,
        tests: tests.clone(),
        things: things.clone(),
        helpers: HashSet::new(),
        contracts: defs.iter().filter(|f| f.body.iter().any(|s| matches!(s.s, S::Needs(_) | S::Promise(_)))).map(|f| f.name.clone()).collect(),
        trust: false,
        guard: None,
        in_promise: false,
        in_spec: false,
    };
    if !c.contracts.is_empty() {
        // the one-line functions that proven code uses, directly or through each other
        let mut todo: Vec<String> = c.contracts.iter().cloned().collect();
        while let Some(n) = todo.pop() {
            let Some(f) = defs.iter().find(|f| f.name == n) else { continue };
            let mut see = |e: &Expr| {
                for d in defs.iter().filter(|d| d.one.is_some() && !c.contracts.contains(&d.name)) {
                    let hit = match e { Expr::Call(m, _) => *m == d.name, Expr::Dot(_, m, _) => d.name.ends_with(&format!(".{}", m.to_lowercase())), _ => false };
                    if hit && c.helpers.insert(d.name.clone()) {
                        todo.push(d.name.clone());
                    }
                }
            };
            prove::walk_b(&f.body, &mut |_| {}, &mut |e, spec| if !spec { see(e) });
            if let Some(e) = &f.one {
                prove::walk(e, &mut |e| see(e));
            }
        }
    }
    for f in &defs {
        c.fp.insert(f.name.clone(), vec![None; f.params.len() + f.locals.len()]);
        c.fnames.insert(f.name.clone(), f.params.clone());
        let ret = if f.one.is_some() || has_value_return(&f.body) { None } else { Some(Ty::Unit) };
        c.fr.insert(f.name.clone(), ret);
    }
    kinds::keep_hidden(&c.things, &defs, &top)?;
    maybe::check(&kinds::KINDS.with(|k| k.borrow().maybe.clone()), &defs, &top)?;
    c.say_kinds(&defs)?;
    for r in &routes {
        for (i, k) in r.kinds.iter().enumerate() {
            c.fp.get_mut(&r.func).unwrap()[i] = k.as_ref().map(|k| match k.as_str() {
                "number" => Ty::Num,
                "text" => Ty::Text,
                "yesno" => Ty::Bool,
                "list" => Ty::List(E::Unknown),
                t => Ty::Thing(things.iter().position(|x| x.0 == t).unwrap_or(0) as u8),
            });
        }
    }
    let (mut passes, mut guessed) = (0, false);
    loop {
        if !c.changed && passes <= 60 {
            guess_routes(&mut c, &routes, &defs, &top);
            guess_kinds(&mut c, &defs);
        }
        for (i, k) in std::mem::take(&mut c.guess) {
            if !c.changed && c.tf[i][k] == Some(Ty::List(E::Unknown)) {
                c.tf[i][k] = Some(Ty::List(E::Text));
                guessed = true;
            }
        }
        c.changed |= std::mem::take(&mut guessed);
        c.fin = !c.changed || passes > 60;
        c.changed = false;
        c.params.clear();
        c.cur = None;
        c.trust = false;
        c.guard = None;
        c.counted = 0;
        let mut main_code = c.block(&top)?;
        // tests start with the values the main program gives its variables, but nothing else it does
        let setup = if c.fin && !js && TEST_MODE.load(std::sync::atomic::Ordering::Relaxed) {
            let quiet: Vec<St> = top
                .iter()
                .filter(|st| {
                    let mut ok = matches!(st.s, S::Assign(..) | S::Live(..) | S::Add(..) | S::AddAt(..) | S::Put(..) | S::SetItem(..) | S::SetField(..));
                    prove::walk_b(std::slice::from_ref(st), &mut |_| {}, &mut |e, _| if let Expr::Call(n, _) = e {
                        ok &= !["ask", "input", "int.input", "visitor", "listen", "fetch", "send", "request", "command", "try_command", "command_worked", "command_mistake", "try_request", "answer_code", "answer_header", "visit", "pressed", "key", "load", "readlines", "wait", "db_read", "db_run", "db_number", "db_text", "db_add", "db_change", "db_remove", "bedrock", "azure_ai"].contains(&n.as_str()) && !n.starts_with("cloud_") && !n.starts_with("queue_") && !WIN_WORDS.contains(&n.as_str());
                    });
                    ok
                })
                .cloned()
                .collect();
            c.block(&quiet)?
        } else {
            String::new()
        };
        if c.tasks {
            main_code = if js { format!("{}await $waitJobs();\n", main_code) } else { format!("tasks_begin();\n{}wait_jobs(g);\n", main_code) };
        }
        if c.watch {
            main_code.push_str("$see(0, g, []);\n");
        }
        if c.fin { wide::settle(|n| defs.iter().find(|f| f.name == n).map(|f| format!("{:?}", &c.fp[n][..f.params.len()]))); }
        let mut fn_code = String::new();
        for f in &defs {
            let ptys = c.fp[&f.name].clone();
            if ptys[..f.params.len()].iter().any(|t| t.is_none()) {
                continue; // never used, so its input types are unknown: skip it
            }
            c.params = f.params.iter().chain(f.locals.iter()).cloned().zip(ptys).collect();
            c.cur = Some(f.name.clone());
            c.counted = 0;
            let proven = c.contracts.contains(&f.name);
            c.trust = proven;
            c.guard = if proven { Some(rid(&f.name)) } else { None };
            // a one-line helper used by proven code gets a second, guarded copy
            let copy = match &f.one {
                Some(e) if c.fin && c.helpers.contains(&f.name) => {
                    c.ln = f.line;
                    c.trust = true;
                    c.guard = Some(rid(&f.name));
                    let v = c.ex(e)?;
                    c.trust = false;
                    c.guard = None;
                    v
                }
                _ => None,
            };
            let body = if let Some(e) = &f.one {
                c.ln = f.line;
                let v = c.ex(e)?;
                match c.need(v)? {
                    None => String::new(),
                    Some((t, code)) => {
                        let (t, code) = match c.fr[&f.name] { Some(w) if !c.faces.is_empty() => c.as_face(w, (t, code)), _ => (t, code) };
                        if let Some(w) = c.fr[&f.name].filter(|w| c.said.contains(&f.name) && merge(*w, t).is_none()) {
                            return Err(dg(f.line, format!("This function says it gives {}, but it gives back {}.", c.kind_name(w), c.kind_name(t)), "change what it says after `gives`, or what's after the `=`.").hl("gives"));
                        }
                        if c.fr[&f.name].is_none() {
                            c.fr.insert(f.name.clone(), Some(t));
                            c.changed = true;
                        }
                        if t == Ty::Unit { format!("{};", code) } else if js { format!("return {};", code) } else { code }
                    }
                }
            } else {
                c.block(&f.body)?
            };
            if c.fin {
                let rt = match c.fr[&f.name] {
                    Some(t) => t,
                    None => return Err(dg(f.line, format!("I couldn't work out what `{}` gives back.", f.name), "make sure at least one  return  gives back a value that doesn't depend on the function itself.").hl(&f.name)),
                };
                let np = f.params.len();
                let lets: String = c.params[np..]
                    .iter()
                    .map(|(n, t)| {
                        let t = t.unwrap_or(Ty::Num);
                        if js { format!("let l_{} = {};\n", rid(n), jdefault(t)) } else { format!("let mut l_{}: {} = {};\n", rid(n), rty(t), rdefault(t)) }
                    })
                    .collect();
                let body = format!("{}{}", lets, body);
                if js {
                    let ps: Vec<String> = c.params[..np].iter().map(|(n, _)| format!("l_{}", rid(n))).collect();
                    let tail = if rt == Ty::Unit || f.one.is_some() { String::new() } else { format!("\nreturn {};", jdefault(rt)) };
                    fn_code.push_str(&format!("\u{2}f_{}\u{3}({}) {{\n{}{}\n}}\n\n", rid(&f.name), ps.join(", "), body, tail));
                    if let Some((t, code)) = copy {
                        fn_code.push_str(&format!("\u{2}p_{}\u{3}({}) {{\n{}{};\n}}\n\n", rid(&f.name), ps.join(", "), if t == Ty::Unit { "" } else { "return " }, code));
                    }
                    if proven {
                        let checks = c.entry_checks(f, np)?;
                        fn_code.push_str(&format!("\u{2}c_{}\u{3}({}) {{\nconst at = $cs.length ? $cs[$cs.length - 1] : {};\n{}return \u{1}f_{}({});\n}}\n\n", rid(&f.name), ps.join(", "), f.line, checks, rid(&f.name), ps.join(", ")));
                    }
                    continue;
                }
                let ps: Vec<String> = c.params[..np].iter().map(|(n, t)| format!(", mut l_{}: {}", rid(n), rty(t.unwrap()))).collect();
                let tail = if rt == Ty::Unit || f.one.is_some() { String::new() } else { format!("\n{}", rdefault(rt)) };
                let arrow = if rt == Ty::Unit { String::new() } else { format!(" -> {}", rty(rt)) };
                let body = if f.one.is_some() && c.fin && trust::COVER.load(std::sync::atomic::Ordering::Relaxed) && f.line <= LIB.with(|l| l.borrow().from) { format!("{}{}", trust::mark(f.line), body) } else { body };
                fn_code.push_str(&format!("fn f_{}(g: &mut G{}){} {{\n{}{}\n}}\n\n", rid(&f.name), ps.concat(), arrow, body, tail));
                if let Some((t, code)) = copy {
                    fn_code.push_str(&format!("fn p_{}(g: &mut G{}){} {{\n{}{}\n}}\n\n", rid(&f.name), ps.concat(), arrow, code, if t == Ty::Unit { ";" } else { "" }));
                }
                if proven {
                    let checks = c.entry_checks(f, np)?;
                    let give: String = c.params[..np].iter().map(|(n, _)| format!(", l_{}", rid(n))).collect();
                    fn_code.push_str(&format!("fn c_{}(g: &mut G{}){} {{\nlet at = call_line({});\n{}f_{}(g{})\n}}\n\n", rid(&f.name), ps.concat(), arrow, f.line, checks, rid(&f.name), give));
                }
            }
        }
        if c.fin {
            let unused: Vec<String> = defs.iter().filter(|f| c.fp[&f.name][..f.params.len()].iter().any(|t| t.is_none())).map(|f| f.name.clone()).collect();
            look::find(&top, &defs, &unused);
            library::collect(&c, &defs, raw.len());
            fn_code.push_str("/*PROOF*/\n");
            if !c.contracts.is_empty() || find_prove(&top) {
                PROOF_IN.with(|p| {
                    *p.borrow_mut() = Some(prove::Input {
                        defs: defs.clone(),
                        top: top.clone(),
                        fp: c.fp.clone(),
                        fr: c.fr.clone(),
                        vars: c.vars.clone(),
                        things: c.things.clone(),
                        tf: c.tf.clone(),
                        fixed: p_fixed.clone(),
                        src: raw.clone(),
                        tasks,
                    })
                });
            } else {
                PROOF_IN.with(|p| *p.borrow_mut() = None);
            }
            let mut names: Vec<&String> = c.vars.keys().collect();
            names.sort();
            let fields: String = names.iter().map(|n| format!("    v_{}: {},\n", rid(n), rty(c.vars[*n]))).collect();
            let inits: String = names.iter().map(|n| format!("v_{}: {}, ", rid(n), rdefault(c.vars[*n]))).collect();
            let src_list: Vec<String> = raw.iter().map(|l| format!("{:?}", no_marks(l))).collect();
            if js {
                let inits: String = names.iter().map(|n| format!("v_{}: {}, ", rid(n), jdefault(c.vars[*n]))).collect();
                let (main_code, fns) = settle_js(&main_code, &fn_code.replace("/*PROOF*/\n", ""));
                let fn_code = fns + "/*PROOF*/\n" + &if cloud_on() { cloud::routes(&c, &routes, &raw) } else { String::new() };
                let mods: Vec<String> = c.py_mods.iter().map(|m| format!("{:?}", m)).collect();
                let lives: Vec<String> = c.live.iter().map(|n| format!("\"v_{}\"", rid(n))).collect();
                let kinds: Vec<String> = c.things.iter().zip(&c.tf).map(|((tn, ps), ts)| format!("{:?}: {{ {} }}", tn, ps.iter().zip(ts).map(|(p, t)| format!("f_{}: () => {}", rid(p), jdefault(t.unwrap_or(Ty::Num)))).collect::<Vec<_>>().join(", "))).collect();
                let mut sums: Vec<String> = c.sums.iter().map(|n| format!("{:?}", n)).collect();
                sums.sort();
                let fits = if (!saved.is_empty() || main_code.contains("$readAs(") || fn_code.contains("$readAs(")) && !cloud_on() { cloud::things(&c) } else { String::new() };
                let out = format!(
                    "const LIVE = [{}]{};\n{}const SRC = [{}];\nconst WHERE = [];\nconst PY_MODS = [{}];\n{}const g = {{ {}}};\n\nasync function run() {{\n{}}}\n\n{}lakStart(run, PY_MODS);\n",
                    lives.join(", "),
                    if lives.is_empty() { String::new() } else { format!(", SUMS = new Set([{}]), THINGS = {{ {} }}", sums.join(", "), kinds.join(", ")) },
                    fits,
                    src_list.join(", "),
                    mods.join(", "),
                    native::js_side(),
                    inits,
                    main_code,
                    fn_code
                );
                return Ok((out, uses_py));
            }
            let mut out = String::from(PRELUDE);
            if uses_py {
                out.push_str(PRELUDE_PY);
            }
            if uses_win {
                out.push_str(if target_windows() { PRELUDE_WIN } else { PRELUDE_UNIX_WIN });
                out.push_str(PRELUDE_DRAW);
            }
            if uses_net {
                out.push_str(PRELUDE_NET);
            }
            out.push_str(&native::rust_side(&native::USED.with(|u| u.borrow().clone()))?);
            if used(MORE_WORDS).is_some() {
                out.push_str(include_str!("prelude_more.rs"));
            }
            if uses_cloud {
                out.push_str(include_str!("prelude_cloud.rs"));
            }
            if uses_db {
                out.push_str(include_str!("prelude_tls.rs"));
                out.push_str(include_str!("prelude_pg.rs"));
                out.push_str(include_str!("prelude_db.rs"));
                // while  all or nothing  is open, nobody else gets a turn, so their lines can't end up in it
                for f in ["fn gil_off() {", "fn gil_tick(g: &mut G) {", "fn take_turn() {", "fn visit_off() {", "fn visit_on() {"] {
                    out = out.replacen(f, &format!("{} if DB_HOLD.with(|h| h.get()) {{ return; }}", f), 1);
                }
            }
            if uses_web || uses_api {
                out.push_str(PRELUDE_WEB);
            }
            if uses_api {
                out.push_str(PRELUDE_API);
                out.push_str(if uses_db { "fn free_start() -> bool { db_free_begin() }\nfn free_stop() { db_free_end() }\n" } else { "fn free_start() -> bool { true }\nfn free_stop() {}\n" });
                if uses_sign {
                    out.push_str(include_str!("prelude_sign.rs"));
                }
                fn_code.push_str(&api_code(&c, &routes, &raw, &alone));
            }
            let code_from = out.len();
            out.push_str(&format!("static SRC: &[&str] = &[{}];\nstatic WHERE: &[&str] = &[];\n\n", src_list.join(", ")));
            for (i, (tn, parts)) in c.things.iter().enumerate() {
                let tys = &c.tf[i];
                if tys.iter().any(|t| t.is_none()) {
                    continue; // never made, so it isn't needed
                }
                let fields: Vec<String> = parts.iter().zip(tys).map(|(p, t)| format!("f_{}: {}", rid(p), rty(t.unwrap()))).collect();
                let shows: Vec<String> = parts.iter().zip(tys).map(|(p, t)| if t.unwrap() == Ty::Py { format!("py_s(&self.f_{})", rid(p)) } else { format!("self.f_{}.show()", rid(p)) }).collect();
                let (row, rec) = (tn.starts_with("row__"), tn.starts_with("rec__"));
                // something seen through an interface shows as itself
                let face = parts[0].starts_with("as_");
                let seen: String = if face { parts.iter().map(|p| format!("if self.f_{0}.0.is_some() {{ return self.f_{0}.show(); }} ", rid(p))).collect() } else { String::new() };
                let fmt: Vec<String> = parts.iter().map(|p| if row { "{}".to_string() } else { format!("{}: {{}}", p) }).collect();
                out.push_str(&format!(
                    "struct T{i} {{ {} }}\nimpl Show for T{i} {{ fn show(&self) -> String {{ {}format!(\"{}{}{}\", {}) }} }}\n\n",
                    fields.join(", "),
                    seen,
                    if row { "[".to_string() } else if rec { "{{".to_string() } else { format!("{}(", plain(tn)) },
                    fmt.join(", "),
                    if row { "]" } else if rec { "}}" } else { ")" },
                    shows.join(", ")
                ));
                let same: Vec<String> = parts.iter().map(|p| format!("self.f_{0} == o.f_{0}", rid(p))).collect();
                out.push_str(&if row || rec || parts[0].starts_with("as_") { format!("impl Same for T{i} {{ fn same(&self, o: &Self) -> bool {{ {} }} }}\n", same.join(" && ")) } else { format!("impl Same for T{i} {{}}\n") });
                let dups: Vec<String> = parts.iter().zip(tys).map(|(p, t)| if t.unwrap() == Ty::Py { format!("f_{0}: self.f_{0}.clone()", rid(p)) } else { format!("f_{0}: self.f_{0}.dup()", rid(p)) }).collect();
                out.push_str(&format!("impl T{i} {{ fn parts(&self) -> Self {{ T{i} {{ {} }} }} }}\n", dups.join(", ")));
                if uses_net {
                    let py = |t: &Option<Ty>| *t == Some(Ty::Py);
                    let js: String = parts.iter().zip(tys).enumerate().map(|(k, (p, t))| format!("o.push_str({:?}); {} ", format!("{}{}", if k > 0 { "," } else { "" }, if row { String::new() } else { format!("\"{}\":", p) }), if py(t) { "o.push_str(\"null\");".to_string() } else { format!("self.f_{}.js_to(o);", rid(p)) })).collect();
                    let takes: Vec<String> = parts.iter().zip(tys).map(|(p, t)| if py(t) { format!("f_{}: py_none()", rid(p)) } else { match (sugar::ready(plain(tn), p), t) {
                        (Some(sugar::Ready::Num(n)), Some(Ty::Num)) => format!("f_{}: part_or(j, {:?}, {:?})?", rid(p), p, n),
                        (Some(sugar::Ready::Text(s)), Some(Ty::Text)) => format!("f_{}: part_or(j, {:?}, {:?}.to_string())?", rid(p), p, s),
                        (Some(sugar::Ready::Bool(b)), Some(Ty::Bool)) => format!("f_{}: part_or(j, {:?}, {})?", rid(p), p, b),
                        _ => format!("f_{}: part_of(j, {:?})?", rid(p), p),
                    } }).map(|x| if c.said.contains(&format!("thing {}", plain(tn))) { x.replacen(": part_or(j,", ": part_left(j,", 1) } else { x }).collect();
                    out.push_str(&format!("impl Js for T{i} {{ fn js_to(&self, o: &mut String) {{ {}o.push('{}'); {}o.push('{}'); }} }}\n", seen.replace(".show()", ".js_to(o)"), if row { '[' } else { '{' }, js, if row { ']' } else { '}' }));
                    if !tys.iter().any(py) {
                        out.push_str(&format!("impl Take for T{i} {{ fn take(j: &J) -> Result<Self, String> {{ Ok(T{i} {{ {} }}) }} fn what() -> String {{ \"{}\".into() }}{} }}\n", takes.join(", "), if row { format!("a list of {}", parts.len()) } else { format!("a {} with {}", plain(tn), parts.join(", ")) }, if row || face { String::new() } else { quick::lists::quick_take(i, parts) }));
                    }
                }
            }
            out.push_str(&format!("struct G {{\nk_: Calls,\n{}}}\n\n", fields));
            if c.keeping() {
                let all: Vec<String> = saved.iter().filter(|n| c.vars.contains_key(*n)).map(|n| format!("({:?}, |g| g.v_{}.js())", n, rid(n))).collect();
                out.push_str(&format!("const KEEP_FILE: &str = {:?};\nstatic KEEPS: &[(&str, fn(&G) -> String)] = &[{}];\n{}", keep_file(), all.join(", "), include_str!("prelude_keep.rs")));
            } else if uses_api {
                out.push_str("fn keep(_: &G) {}\n\n");
            }
            out.push_str(&format!(
                "fn program() {{\n    room_open();\n    {}\n    let mut g = G {{ k_: calls_here(), {}}};\n    g_here(&mut g);\n    {}run(&mut g);\n    {}flush_out();\n    {}\n    {}\n}}\n{}\n\n",
                if c.debug { "STEP.with(|s| s.set(true)); eprintln!(\"Debugging: Enter = run the next line, v = show variables, c = keep running, q = stop\");" } else { "" },
                inits,
                if c.keeping() { "keep_start(&g);\n    " } else { "" },
                if c.keeping() { "keep(&g);\n    " } else { "" },
                if uses_py { "py_finish();" } else { "" },
                if uses_win { "w_finish();" } else { "" },
                if uses_win && !target_windows() {
                    "fn main() {\n    enable_vt();\n    window_main(program);\n}"
                } else if uses_win || uses_py {
                    // windows and Python want the program's first thread
                    "fn main() {\n    enable_vt();\n    stack_room(if cfg!(windows) { 1 << 20 } else { 8 << 20 });\n    program();\n}"
                } else {
                    // a thread with lots of room, for functions that call themselves many times
                    "fn main() {\n    enable_vt();\n    match std::thread::Builder::new().stack_size(256 << 20).spawn(|| { stack_room(256 << 20); program() }) {\n        Ok(t) => if t.join().is_err() { std::process::exit(101) },\n        Err(_) => program(),\n    }\n}"
                }
            ));
            out.push_str(&format!("const ONE_CORE: bool = {};\n", !quick::share_out(&main_code, &fn_code)));
            let (main_code, fn_code) = {
                // may the program's own variables live in its lines, and not where everything can get to them?
                let mine = !c.debug && !c.keeping() && !uses_api && !TEST_MODE.load(std::sync::atomic::Ordering::Relaxed) && !main_code.contains("dbg_") && !fn_code.contains("dbg_") && !main_code.contains("tasks_begin()");
                // what a test file sets up first uses the functions too
                let setup = if TEST_MODE.load(std::sync::atomic::Ordering::Relaxed) { &setup[..] } else { "" };
                quick::both(&main_code, &fn_code, &fields, mine, &format!("{}{}", &out[code_from..], setup))
            };
            out.push_str(&tables::extra(&main_code, &fn_code));
            out.push_str(&format!("fn run(g: &mut G) {{\n{}}}\n\n", main_code));
            if TEST_MODE.load(std::sync::atomic::Ordering::Relaxed) {
                let around_test = |n: &str| if around.contains(&n) { format!("Some(|g: &mut G| {{ let _ = f_{}(g); }})", n) } else { "None".to_string() };
                let list: Vec<String> = c.tests.iter().map(|(n, title, ln)| format!("({:?}, {}, |g: &mut G| {{ let _ = f_{}(g); }})", title, ln, rid(n))).collect();
                out.push_str(&format!("fn run_tests(g: &mut G) -> i32 {{\n    {}test_setup(g);\n    let t: Vec<(&'static str, usize, fn(&mut G))> = vec![{}];\n    run_test_list(g, t, {}, {})\n}}\n\nfn test_setup(g: &mut G) {{\n{}}}\n\n", if main_code.starts_with("tasks_begin();") { "tasks_begin();\n    " } else { "" }, list.join(", "), around_test("lak_test_before"), around_test("lak_test_after"), setup));
            }
            let dumps: Vec<String> = names.iter().filter_map(|n| c.vshow(c.vars[*n], &format!("g.v_{}", rid(n))).map(|code| format!("({:?}, {})", n, code))).collect();
            out.push_str(&format!("fn dump_globals(g: &G) -> Vec<(&'static str, String)> {{\n    vec![{}]\n}}\n\n", dumps.join(", ")));
            out.push_str(&fn_code);
            let word = |t: Ty| match t {
                Ty::Thing(i) => format!("a {}", c.things[i as usize].0),
                other => tname(other),
            };
            let info = TypeInfo {
                vars: c.looped.iter().chain(c.vars.iter()).filter(|(k, _)| !k.ends_with("4b")).map(|(k, v)| (no_marks(k), word(*v))).collect(),
                params: {
                    // a function that's used with more than one kind takes anything
                    let mut all: HashMap<String, HashMap<String, String>> = HashMap::new();
                    for (k, v) in &c.fp {
                        let f = all.entry(no_marks(k)).or_default();
                        for (n, t) in c.fnames[k].iter().zip(v) {
                            let t = t.map(word).unwrap_or_default();
                            let was = f.entry(no_marks(n)).or_insert_with(|| t.clone());
                            if *was != t { *was = "anything".into(); }
                        }
                    }
                    all
                },
                rets: {
                    let mut all: HashMap<String, String> = HashMap::new();
                    for (k, v) in &c.fr {
                        let t = v.map(word).unwrap_or_default();
                        let was = all.entry(no_marks(k)).or_insert_with(|| t.clone());
                        if *was != t { *was = "anything".into(); }
                    }
                    all
                },
                parts: c.things.iter().zip(&c.tf).map(|(t, f)| (no_marks(&t.0), f.iter().map(|x| x.map(word).unwrap_or_default()).collect())).collect(),
            };
            TYPES.with(|t| *t.borrow_mut() = Some(info));
            return Ok((out, uses_py));
        }
        passes += 1;
    }
}

// Finds as many mistakes as possible: after each one, that line is set aside and the
// program is checked again.
// a mistake about a `when` block shouldn't talk about functions
fn say_when(d: Diag, lines: &[String]) -> Diag {
    let is_when = |l: usize| lines.get(l.wrapping_sub(1)).map_or(false, |l| l.trim_start().to_lowercase().starts_with("when "));
    let on = d.msg.rsplit("line ").next().and_then(|x| x.trim_end_matches('.').parse::<usize>().ok());
    if !(is_when(d.line) || on.map_or(false, is_when)) {
        return d;
    }
    let f = |s: String| s.replace("`function`", "`when`").replace("end function", "end when");
    Diag { msg: f(d.msg), fix: f(d.fix), hl: d.hl.map(|h| if h == "function" { "when".into() } else { h }), swap: d.swap.map(f), ..d }
}

// the names a program makes itself: they're never taken for a word from another language
fn names_in(lines: &[String]) -> HashSet<String> {
    let mut out = HashSet::new();
    for l in lines {
        let low = l.trim().to_lowercase();
        let mut words = low.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| !w.is_empty());
        let first = words.next().unwrap_or("");
        if matches!(first, "function" | "thing" | "choices" | "remember") {
            out.extend(words.take(2).map(String::from));
        } else if low.strip_prefix(first).map_or(false, |r| r.trim_start().starts_with('=') && !r.trim_start().starts_with("==")) {
            out.insert(first.to_string());
        }
    }
    out
}
// puts the finishing touches to a mistake, now that the whole line can be seen
fn better(mut d: Diag, lines: &[String], ends: &HashMap<usize, &'static str>, own: &HashSet<String>) -> Diag {
    let mut idx = d.line.wrapping_sub(1);
    // a list over many lines: point at the one with the mistake on it
    if lines.get(idx).map_or(false, |l| find_hl(l, &d).is_none()) {
        if let Some((_, z)) = easy::groups(lines).into_iter().find(|g| g.0 == idx) {
            if let Some(k) = (idx + 1..=z).find(|k| find_hl(&lines[*k], &d).is_some()) {
                d.line = k + 1;
                idx = k;
            }
        }
    }
    let Some(raw) = lines.get(idx) else { return d };
    let (code, note) = split_comment(raw);
    let code = code.trim_end();
    let line = |s: String| if note.is_empty() { s } else { format!("{}  {}", s, note) };
    if let (true, Some(w)) = (d.msg.contains("` needs 0 inputs but got") && d.fix == "give it 0 inputs.", d.msg.split('`').nth(1).map(String::from)) {
        d.msg = format!("`{}` doesn't take any inputs.", w);
        d.fix = format!("write it like: {}()", w);
    }
    // `pet` needs 2 inputs but got 1:   says which ones
    if let (true, Some(w)) = (d.fix.starts_with("give it ") && d.msg.contains(" but got "), d.msg.split('`').nth(1)) {
        let made = lines.iter().find_map(|l| {
            let l = split_comment(l).0.trim().to_string();
            let (kind, rest) = l.split_once(' ')?;
            let r = rest.trim().get(..w.len()).filter(|n| n.eq_ignore_ascii_case(w)).and(rest.trim().get(w.len()..))?;
            let r = match kind { "function" => r.split('=').next()?, "thing" => r.trim_start().strip_prefix("has ")?, _ => return None };
            r.starts_with([' ', '(']).then_some(()).or((kind == "thing").then_some(()))?;
            // a as number, b as list of text gives number:   only the names
            let r = r.split(" gives ").next().unwrap_or(r);
            let kinds = r.contains(" as ");
            let names: Vec<String> = r.trim().trim_matches(['(', ')']).split(if kind == "thing" || kinds { &[','][..] } else { &[',', ' '][..] }).filter_map(|n| n.split_whitespace().find(|w| *w != "private")).map(String::from).collect();
            (!names.is_empty()).then(|| names.join(", "))
        });
        if let Some(n) = made {
            d.fix = format!("write it like: {}({})", w, n);
        }
    }
    if let (true, Some(w)) = (d.msg.starts_with("I don't understand `"), d.msg.split('`').nth(1)) {
        if builtin(w).is_some() && code.contains(&format!("){}(", w)) || code.contains(&format!(") {}(", w)) && code.starts_with(&format!("{}(", w)) {
            return Diag { msg: "This line has two instructions on it.".into(), fix: format!("put the second `{}` on a line of its own.", w), hl: Some(format!("{}(", w)), ..d };
        }
    }
    // `end function` further to the left than an `if` that's still open: that `if` is the one with no end
    let open = if d.msg.starts_with("`end ") && d.msg.contains("doesn't match the `") {
        let deep = |l: &str| l.len() - l.trim_start().len();
        let at = d.msg.rsplit("on line ").next().and_then(|n| n.trim_end_matches('.').parse::<usize>().ok());
        at.filter(|k| *k > 0 && *k <= lines.len() && deep(&lines[*k - 1]) > deep(raw)).map(|k| (k, d.msg.split("doesn't match the `").nth(1).and_then(|x| x.split('`').next()).unwrap_or("if").to_string()))
    } else if d.msg.starts_with("Building a thing on another one needs") {
        fix::unclosed(lines, idx)
    } else {
        None
    };
    if let Some((k, what)) = open {
        return better(never_ends(&what, k), lines, ends, own);
    }
    // if it fals
    if let [a, b, c] = code.to_lowercase().split_whitespace().collect::<Vec<_>>()[..] {
        if a == "if" && b == "it" && c != "fails" && lev(c, "fails") <= 2 {
            return Diag { line: d.line, msg: "Lakerek writes this as `if it fails`.".into(), fix: "it says what to do when something in the `try` goes wrong.".into(), instead: Some(line("if it fails".into())), ..Default::default() };
        }
    }
    // where the block probably stops: the last line under it that's further to the right
    if d.msg.contains("` never ends.") {
        let deep = |l: &str| l.len() - l.trim_start().len();
        let first = |l: &str| l.trim_start().trim_start_matches(['}', ' ']).split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("").to_lowercase();
        // else, except... go with the block above them
        let same = |l: &str| deep(l) == deep(raw) && matches!((first(raw).as_str(), first(l).as_str()), ("if" | "else" | "unless", "else" | "elif" | "elseif" | "elsif") | ("try", "if" | "except" | "catch" | "finally") | ("check", "is" | "case" | "otherwise" | "default")) && (first(raw) != "try" || first(l) != "if" || l.trim().to_lowercase().starts_with("if it "));
        let mine: Vec<usize> = (idx + 1..lines.len()).take_while(|k| lines[*k].trim().is_empty() || deep(&lines[*k]) > deep(raw) || same(&lines[*k])).filter(|k| !lines[*k].trim().is_empty()).collect();
        if let Some(k) = mine.iter().find(|k| first(&lines[**k]) == "function") {
            return dg(k + 1, "Functions must be made on their own, not inside loops, ifs or other functions.", "move this function to the top of your file.").hl("function").stop();
        }
        let last = mine.last().copied();
        let what = d.msg.split('`').nth(1).unwrap_or("if").to_string();
        d.close = last.map(|k| (k - idx, what.clone()));
        if let Some(k) = last.filter(|k| k + 1 < lines.len()) {
            d.fix = format!("add a line with  end {}  after line {}, or wherever it should stop.", what, k + 1);
        }
        return d;
    }
    // the `break` at the end of a  case  only ends that case
    if matches!(code.trim().trim_end_matches(';').to_lowercase().as_str(), "break") {
        let deep = |l: &str| l.len() - l.trim_start().len();
        let above = lines[..idx].iter().rev().find(|l| !l.trim().is_empty() && deep(l) < deep(raw));
        if above.map_or(false, |l| matches!(l.trim().split(|c: char| !c.is_alphanumeric()).next().unwrap_or(""), "case" | "default" | "is" | "otherwise")) {
            return Diag { line: d.line, msg: "Lakerek doesn't need `break` in a check: only the lines that match run.".into(), fix: "delete it.".into(), hl: Some("break".into()), instead: Some(line(String::new())), ..Default::default() };
        }
    }
    // it's a line from another language
    let half = code.matches('"').count() % 2 == 1 && !code.contains('\'');
    if half && d.msg.contains("as a word.") {
        return Diag { msg: "Some text is missing one of its quote marks.".into(), fix: "put a \" at both ends of it, like: \"hello\"".into(), swap: None, instead: None, hl: Some("\"".into()), ..d };
    }
    if let Some(s) = Some(()).filter(|_| !half).and_then(|_| foreign::look(raw, &|w| own.contains(w), ends.get(&idx).copied())) {
        let squash = |t: &str| t.chars().filter(|c| !c.is_whitespace()).collect::<String>();
        if s.line.as_ref().map_or(true, |l| squash(l) != squash(raw) || l.starts_with("end ")) {
            return Diag { line: d.line, msg: s.msg, fix: s.fix, instead: s.line, stop: d.stop, ..Default::default() };
        }
    }
    if let Some(s) = foreign::nearly(code.trim(), &|w| own.contains(w), &d.msg, d.hl.as_deref().unwrap_or("")) {
        let l = s.line.map(|l| format!("{}{}", &code[..code.len() - code.trim_start().len()], line(l)));
        return Diag { line: d.line, msg: s.msg, fix: s.fix, instead: l, stop: d.stop, ..Default::default() };
    }
    // the block that this `end` closes starts with a word from another language
    if d.msg.starts_with("There's an `end` here") {
        let deep = |l: &str| l.len() - l.trim_start().len();
        for k in (0..idx).rev().filter(|k| deep(&lines[*k]) == deep(raw)) {
            let was = lines[k].trim_start().to_lowercase();
            if ["repeat ", "for ", "foreach ", "while ", "until ", "switch ", "match ", "def ", "fun ", "func ", "fn "].iter().any(|w| was.starts_with(w)) {
                if let Some(s) = foreign::look(&lines[k], &|w| own.contains(w), None).filter(|s| s.line.is_some()) {
                    return Diag { line: k + 1, msg: s.msg, fix: s.fix, instead: s.line, ..Default::default() };
                }
            }
        }
    }
    // "{upper("hi")}"
    let (mut inside, mut quoted, mut turned, mut new) = (false, false, 0, String::new());
    for (i, c) in code.char_indices() {
        match c {
            '"' if inside => {
                turned += 1;
                new.push('\'');
                continue;
            }
            '"' => quoted = !quoted,
            '{' if quoted && code[i..].contains('}') => inside = true,
            '}' => inside = false,
            _ => {}
        }
        new.push(c);
    }
    if turned > 0 && turned % 2 == 0 && !inside && !quoted && !code.contains('\'') && lex(&new, 1).is_ok() {
        return Diag { line: d.line, msg: "The quote marks inside { } end the text too early.".into(), fix: "use ' ' inside { } when the text itself has \" \" around it.".into(), hl: d.hl.clone(), instead: Some(line(new)), ..Default::default() };
    }
    let hl = d.hl.clone().unwrap_or_default();
    // max(scores)
    if (d.msg.starts_with("`max` needs 2") || d.msg.starts_with("`min` needs 2")) && d.msg.ends_with("got 1.") {
        let big = d.msg.starts_with("`max`");
        let (w, now) = if big { ("max", "biggest") } else { ("min", "smallest") };
        return Diag { msg: format!("`{}` compares numbers one by one. For a whole list, the word is `{}`.", w, now), fix: format!("like: {}(scores)", now), hl: Some(w.into()), swap: Some(now.into()), ..d };
    }
    // self.name
    if d.msg.contains("never given a value") && matches!(hl.as_str(), "self" | "this") {
        return Diag { msg: format!("Lakerek writes `{}` as `me`.", hl), fix: "`me` is the thing that a function like  function player.hit  belongs to.".into(), swap: Some("me".into()), ..d };
    }
    // null, None...
    if d.msg.contains("never given a value") && matches!(hl.as_str(), "null" | "none" | "nil" | "undefined" | "nobody") {
        return Diag { msg: format!("Lakerek has no `{}`: every name always holds something.", hl), fix: "where a thing goes, write  nothing . Anything else starts with an empty value:  \"\" for text, 0 for a number, [] for a list, no for a check.".into(), swap: None, ..d };
    }
    // 5 = x
    if let Some((a, z)) = code.split_once('=').map(|(a, z)| (a.trim(), z.trim())).filter(|(a, z)| a.parse::<f64>().is_ok() && !z.is_empty() && z.chars().all(|c| c.is_alphanumeric() || c == '_')) {
        return Diag { line: d.line, msg: "The name goes on the left of the `=`, and its value on the right.".into(), fix: "swap them round.".into(), hl: Some(a.to_string()), instead: Some(line(format!("{} = {}", z, a))), ..Default::default() };
    }
    // menu = (pizza = 200, burger = 150)    menu = (pizza: 200, burger: 150)
    if d.msg.starts_with("A `(` is missing its closing") || d.msg.starts_with("Lakerek doesn't use `:`") {
        let menu = code.split_once('(').filter(|(a, _)| a.trim_end().ends_with('=')).and_then(|(a, z)| {
            let bits = plain::commas(z.trim_end().strip_suffix(')')?);
            let all: Option<Vec<String>> = bits.iter().map(|b| {
                let (k, mut v) = b.split_once(|c| c == '=' || c == ':')?;
                // pizza:price=200
                if let Some((w, x)) = v.split_once('=').filter(|(w, _)| w.trim().chars().all(|c| c.is_alphanumeric() || c == '_')) { if !w.is_empty() { v = x; } }
                let (k, v) = (k.trim(), v.trim());
                let bare = k.trim_matches(|c| c == '"' || c == '\'');
                if v.is_empty() || v.starts_with('=') || !bare.starts_with(char::is_alphabetic) || !bare.chars().all(|c| c.is_alphanumeric() || c == '_' || c == ' ') { return None; }
                Some(if k.contains([' ', '"', '\'']) { format!("\"{}\" = {}", bare, v) } else { format!("{} = {}", k, v) })
            }).collect();
            all.filter(|x| x.len() > 1).map(|x| format!("{} dictionary({})", a.trim_end(), x.join(", ")))
        });
        if let Some(m) = menu {
            return Diag { line: d.line, msg: "Names with values go in a `dictionary`.".into(), fix: "put the word dictionary before the `(`.".into(), hl: Some("(".into()), instead: Some(line(m)), ..Default::default() };
        }
    }
    // {"Sam": 16, "Jo": 9}
    if let (true, Some(s), Some(e)) = (hl == "{" && code.contains(':'), code.find('{'), code.rfind('}').filter(|e| *e + 1 == code.trim_end_matches(')').len())) {
        let bits: Vec<Option<String>> = code.get(s + 1..e).unwrap_or("").split(',').filter(|x| !x.trim().is_empty()).map(|x| x.split_once(':').map(|(k, v)| {
            let k = k.trim();
            format!("{}, {}", if k.chars().all(|c| c.is_alphanumeric() || c == '_') { format!("\"{}\"", k) } else { k.to_string() }, v.trim())
        })).collect();
        if let Some(all) = bits.into_iter().collect::<Option<Vec<_>>>() {
            d.msg = "Lakerek writes this as a `dictionary`.".into();
            d.fix = "put each key, then its value, with commas between them.".into();
            d.swap = None;
            d.instead = Some(line(format!("{}dictionary({}){}", &code[..s], all.join(", "), &code[e + 1..])));
            return d;
        }
    }
    // "say \"hi\""   'it\'s'
    if code.contains('\\') && (hl == "\\" || d.msg.starts_with("Some text starts with a quote mark")) {
        for (q, other) in [('"', '\''), ('\'', '"')] {
            let inner = format!("\\{}", q);
            let (Some(s), Some(e)) = (code.find(q), code.rfind(q)) else { continue };
            if code.contains(&inner) && s < e && !code[s..e].contains(other) && !(q == '"' && code[s..e].contains('{')) {
                d.msg = format!("Lakerek doesn't use `\\` to put {} inside text.", q);
                d.fix = format!("put {} around the text instead.", other);
                d.hl = Some(inner.clone());
                d.swap = None;
                d.instead = Some(line(format!("{}{}{}{}{}", &code[..s], other, code[s + 1..e].replace(&inner, &q.to_string()), other, &code[e + 1..])));
                return d;
            }
        }
    }
    // loop i in 1 to 5
    if hl == "to" && code.trim_start().to_lowercase().starts_with("loop ") && code.contains(" in ") {
        d.msg = "To count, say how many rounds.".into();
        d.fix = "like: loop 5 . In it, `count` is the number of the round.".into();
        d.instead = Some(line(code.replacen(" in ", " from ", 1)));
        return d;
    }
    let open = |s: &str| lex(s, 1).ok().map(|t| t.iter().map(|x| x.is("(") as i32 - x.is(")") as i32).sum::<i32>());
    if d.msg.contains("missing its closing `)`") && open(code) == Some(1) {
        d.instead = Some(line(format!("{})", code)));
    } else if d.msg == "I don't understand `)` here." && open(code) == Some(-1) && code.ends_with(')') {
        d = Diag { msg: "There's one `)` too many on this line.".into(), fix: "delete it.".into(), instead: Some(line(code[..code.len() - 1].to_string())), ..d };
    } else if d.msg.starts_with("Some text starts with a quote mark") {
        let q = if code.contains('"') { '"' } else { '\'' };
        // print(hello")
        let lost = code.strip_suffix(')').and_then(|c| c.strip_suffix(q)).and_then(|c| c.split_once('(')).filter(|(_, t)| !t.contains(['"', '\'', ',']) && !t.trim().is_empty());
        let tail = code.len() - code.trim_end_matches(')').len();
        let fixed = if let Some((a, t)) = lost {
            Some(format!("{}({}{}{})", a, q, t, q))
        } else if tail > 0 {
            // print("hello)
            Some(format!("{}{}{}", &code[..code.len() - tail], q, &code[code.len() - tail..]))
        } else {
            None
        };
        if let Some(f) = fixed.filter(|f| open(f) == Some(0)) {
            if lost.is_some() {
                d.msg = "Some text is missing its first quote mark.".into();
                d.fix = format!("put a {} in front of it too.", q);
            }
            d.instead = Some(f);
        }
    } else if d.msg == "I don't understand `,` here." {
        // 1,000
        let c: Vec<char> = code.chars().collect();
        let big = (1..c.len()).find(|i| c[*i] == ',' && c[i - 1].is_ascii_digit() && c.len() > i + 3 && c[i + 1..i + 4].iter().all(|x| x.is_ascii_digit()) && !c.get(i + 4).map_or(false, |x| x.is_ascii_digit()));
        if let Some(i) = big {
            d.msg = "Numbers don't have commas in them.".into();
            d.fix = "write it without. To show it with commas, use  commas(number) .".into();
            d.instead = Some(line(c[..i].iter().chain(&c[i + 1..]).collect()));
        }
    }
    // if found        if not found
    if d.instead.is_none() && (d.msg.ends_with("needs a check, but this is a thing.") || d.msg.ends_with("and this is a thing.")) {
        let head = code.trim_start();
        let from = ["if ", "else if ", "loop while "].iter().find(|w| head.starts_with(**w)).map(|w| code.len() - head.len() + w.len());
        if let Some(p) = from {
            let rest = code[p..].trim_start();
            let (no, name) = rest.strip_prefix("not ").map_or((false, rest), |r| (true, r.trim_start()));
            let n = name.find(|c: char| !c.is_alphanumeric() && c != '_' && c != '.').unwrap_or(name.len());
            let after = name[n..].trim_start();
            if n > 0 && (after.is_empty() || after.starts_with(',') || after.starts_with("then ")) {
                d.instead = Some(line(format!("{}{} is {}{}", &code[..p], &name[..n], if no { "nothing" } else { "not nothing" }, &name[n..])));
            }
        }
    }
    // "x" in quotes is only a good guess where some text could go
    let quoted = d.hl.as_ref().map(|h| format!("\"{}\"", h));
    if d.swap.is_some() && d.swap == quoted && d.msg.contains("never given a value") {
        let c: Vec<char> = raw.chars().collect();
        let fits = find_hl(raw, &d).map_or(false, |(s, e)| {
            let before: String = c[..s].iter().collect::<String>().trim_end().to_string();
            let after = c[e..].iter().collect::<String>();
            let after = split_comment(&after).0.trim_start().to_string();
            let value = before.strip_suffix('=').map_or(false, |b| !b.is_empty() && b.trim().chars().all(|c| c.is_alphanumeric() || c == '_') && !b.trim().starts_with(|c: char| c.is_ascii_digit()));
            let word = before.trim_start().chars().all(|c| c.is_alphanumeric() || c == '_') && !before.trim().is_empty() && !matches!(before.trim(), "if" | "loop" | "return" | "check");
            before.matches('"').count() % 2 == 0 && (before.ends_with(['(', ',']) || value || word) && (after.is_empty() || after.starts_with([')', ',']))
        });
        if !fits {
            d.swap = None;
            if let Some(h) = &d.hl {
                d.fix = format!("give it a value on a line above, like:  {} = 0", h);
            }
        }
    }
    d
}

fn check_all(src: &str) -> (Vec<Diag>, Option<(String, bool)>) {
    let src = match looks::lift(src) { Ok(x) => x.0, Err(d) => return (vec![d], None) };
    let src = src.as_str();
    let mut lines: Vec<String> = src.lines().map(String::from).collect();
    let mut out: Vec<Diag> = Vec::new();
    let mut set_aside: HashSet<String> = HashSet::new();
    let mut tried_fix: HashSet<usize> = HashSet::new();
    let ends = foreign::closers(&lines);
    let own = names_in(&lines);
    for _ in 0..60 {
        match compile(&lines.join("\n")) {
            Ok(mut c) => {
                out.sort_by_key(|d| d.line);
                if out.is_empty() {
                    out = run_proofs(src);
                    c.0 = c.0.replacen("/*PROOF*/", &guards(false), 1);
                }
                ended(&mut out);
                let ok = out.is_empty();
                return (out, if ok { Some(c) } else { None });
            }
            Err(d) => {
                let d = say_when(d, &lines);
                let d = better(d, &lines, &ends, &own);
                let idx = d.line.wrapping_sub(1);
                // a variable whose line was set aside isn't really missing
                let echo = d.msg.contains("never given a value") && d.hl.as_ref().map_or(false, |h| set_aside.contains(h));
                // an unfinished `if`/`loop`: say so once, close it at the bottom, and keep checking the rest
                if d.msg.starts_with("This `") && d.msg.contains("` never ends.") {
                    // a mistake on that line itself is the real reason
                    if !out.iter().any(|o| o.msg.contains("` never ends.") || o.line == d.line) {
                        out.push(d.clone());
                    }
                    let what = d.msg.split('`').nth(1).unwrap_or("if").to_string();
                    lines.push(format!("end {}", what));
                    continue;
                }
                if !echo && !out.iter().any(|o| o.line == d.line && !o.msg.contains("` never ends.")) {
                    out.push(d.clone());
                }
                if idx >= lines.len() {
                    break;
                }
                let indent: String = lines[idx].chars().take_while(|c| c.is_whitespace()).collect();
                // first try our own suggested fix, so the rest of the file still makes sense
                if !tried_fix.contains(&idx) {
                    if let Some(fixed) = instead(&lines[idx], &d) {
                        tried_fix.insert(idx);
                        lines[idx] = format!("{}{}", indent, fixed);
                        continue;
                    }
                }
                if d.stop {
                    break;
                }
                let was = lines.clone();
                let l = lines[idx].trim().to_lowercase();
                let first = l.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("").to_string();
                if let (true, Some(n)) = (first == "loop", l.split_whitespace().nth(1)) {
                    set_aside.insert(n.to_string());
                }
                if let Some((name, _)) = l.split_once('=') {
                    let name = name.trim();
                    let name = ["saved ", "live ", "fixed "].iter().find_map(|w| name.strip_prefix(w)).unwrap_or(name).trim();
                    if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                        set_aside.insert(name.to_string());
                    }
                }
                lines[idx] = match first.as_str() {
                    "if" if !l.contains(',') => format!("{}if true", indent),
                    "else" if l.starts_with("else if") => format!("{}else if true", indent),
                    "loop" if !top_comma(&l) => format!("{}loop", indent),
                    "function" | "end" | "else" | "check" => break,
                    // popup, card... with their own  end : without this line that `end` would look wrong too
                    w if PAGE_BLOCKS.contains(&w) && lines[idx + 1..].iter().any(|l| l.trim().eq_ignore_ascii_case(&format!("end {}", w))) => break,
                    // the gap in front stays, so it still shows which block this line is in
                    _ => format!("{}#", indent),
                };
                // the lines that carry on from this one go with it
                if let Some((a, z)) = easy::groups(&was).into_iter().find(|g| g.0 <= idx && idx <= g.1) {
                    lines[a + 1..=z].iter_mut().for_each(|l| l.clear());
                    if a != idx {
                        lines[a].clear();
                    }
                }
            }
        }
    }
    out.sort_by_key(|d| d.line);
    ended(&mut out);
    (out, None)
}

// ----------------------------------------------------------------- import "proof"

// a program that was proven before doesn't need proving again (unless it, or Lakerek, changed)
fn proof_file(src: &str) -> Option<PathBuf> {
    let me = std::env::current_exe().ok()?;
    let m = std::fs::metadata(me).ok()?;
    let when = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    Some(std::env::temp_dir().join("lakerek-cache").join(format!("proof-{:016x}.txt", hash(&format!("{} {} {}", when, m.len(), src)))))
}
fn run_proofs(src: &str) -> Vec<Diag> {
    GRADES.with(|g| g.borrow_mut().clear());
    let Some(input) = PROOF_IN.with(|p| p.borrow_mut().take()) else { return vec![] };
    let want = REPORT.with(|r| r.borrow().is_some()); // `lakerek prove` always does the work again
    let file = proof_file(src);
    if let (Some(t), false) = (file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()), want) {
        if t.ends_with("done\n") {
            GRADES.with(|g| *g.borrow_mut() = t.lines().filter_map(|l| l.split_once('=')).map(|(n, v)| (n.to_string(), v == "true")).collect());
            return vec![];
        }
    }
    let rep = prove::prove_program(&input);
    GRADES.with(|g| *g.borrow_mut() = rep.exact.clone());
    let out = rep.mistakes.clone();
    if let (Some(f), true) = (file, out.is_empty() && rep.items.iter().all(|x| x.ok)) {
        let _ = std::fs::create_dir_all(f.parent().unwrap());
        let _ = std::fs::write(f, rep.exact.iter().map(|(n, v)| format!("{}={}\n", n, v)).collect::<String>() + "done\n");
    }
    REPORT.with(|r| *r.borrow_mut() = Some(rep));
    out
}
// xq_name(v): in a function proven for whole numbers, stop before a number gets too big to be exact
fn guards(js: bool) -> String {
    GRADES.with(|g| {
        g.borrow()
            .iter()
            .map(|(n, exact)| {
                let n = rid(n);
                match (js, exact) {
                    (true, true) => format!("const xq_{} = exact_or_stop;\n", n),
                    (true, false) => format!("const xq_{} = v => v;\n", n),
                    (false, true) => format!("#[inline(always)] fn xq_{}(v: f64, line: usize) -> f64 {{ exact_or_stop(v, line) }}\n", n),
                    (false, false) => format!("#[inline(always)] fn xq_{}(v: f64, _: usize) -> f64 {{ v }}\n", n),
                }
            })
            .collect()
    })
}
// what `lakerek prove file.lak` shows
fn show_report(rep: &prove::Report, j: &Joined, file: &str, secs: f64) {
    let color = std::io::stdout().is_terminal();
    if color {
        enable_vt();
    }
    let (red, green, bold, dim, rst) = if color { ("\x1b[31m", "\x1b[32m", "\x1b[1m", "\x1b[2m", "\x1b[0m") } else { ("", "", "", "", "") };
    println!("Proving {}\n", file);
    let mut round = false;
    for x in &rep.items {
        let (fi, l, _) = j.from.get(x.line.wrapping_sub(1)).copied().unwrap_or((0, x.line, x.line));
        let place = if fi == 0 { format!("line {}", l) } else { format!("{}, line {}", j.files[fi], l) };
        let name = if x.name.is_empty() { "the main program" } else { x.name.as_str() };
        let tag = if x.ok { format!("{green}{bold}PROVEN    {rst}") } else { format!("{red}{bold}NOT PROVEN{rst}") };
        let star = x.ok && !x.exact && !x.name.is_empty();
        let slow = if x.secs >= 1.0 { format!("  ({:.1} seconds)", x.secs) } else { String::new() };
        println!("  {} {bold}{}{rst}{}  {dim}{}{}{rst}", tag, name, if star { " *" } else { "" }, place, slow);
        round |= star;
        for n in &x.needs {
            println!("             {dim}if{rst}   {}", n);
        }
        for p in &x.promises {
            println!("             {dim}then{rst} {}", p);
        }
        for (_, f) in x.found.iter().filter(|f| !f.1.contains("0 = 0")).take(4) {
            println!("             {dim}worked out by itself: {}{rst}", f);
        }
    }
    let ok = rep.items.iter().filter(|x| x.ok).count();
    println!("\n{} of {} proven, in {:.1} seconds.", ok, rep.items.len(), secs);
    if ok > 0 {
        println!("{dim}PROVEN means: for every input that fits the `if` lines, it always finishes, never crashes,\nand every `then` line is true. Inputs from the rest of your program are checked first.{rst}");
    }
    if round {
        println!("{dim}* true in exact maths. This one uses decimals (or square roots), which computers round a tiny bit.\n  For a proof about the exact numbers your program makes, add a line like:  needs whole(n){rst}");
    }
}

// ----------------------------------------------------------------- showing mistakes

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

// where the red part is on the line (character positions)
fn find_hl(text: &str, d: &Diag) -> Option<(usize, usize)> {
    let h = d.hl.as_ref()?;
    let lower: Vec<char> = text.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect();
    let hc: Vec<char> = h.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect();
    if hc.is_empty() || hc.len() > lower.len() {
        return None;
    }
    // "Price: " + price     a name isn't looked for inside a text, unless it's in its { }
    let (mut q, mut hole, mut first) = (None::<char>, false, None);
    for i in 0..=lower.len() - hc.len() {
        let words = q.is_some() && !hole;
        if lower[i..i + hc.len()] == hc[..] {
            let before_ok = i == 0 || !is_word(lower[i - 1]) || !is_word(hc[0]);
            let after_ok = i + hc.len() >= lower.len() || !is_word(lower[i + hc.len()]) || !is_word(hc[hc.len() - 1]);
            if before_ok && after_ok {
                if !words || !is_word(hc[0]) {
                    return Some((i, i + hc.len()));
                }
                first.get_or_insert((i, i + hc.len()));
            }
        }
        match (q, lower[i]) {
            (Some(x), c) if c == x => (q, hole) = (None, false),
            (Some('"'), '{') => hole = true,
            (Some(_), '}') => hole = false,
            (None, c @ ('"' | '\'')) => q = Some(c),
            _ => {}
        }
    }
    first
}

fn span(text: &str, d: &Diag) -> (usize, usize) {
    if let Some(s) = find_hl(text, d) {
        return s;
    }
    let chars: Vec<char> = text.chars().collect();
    let start = chars.iter().position(|c| !c.is_whitespace()).unwrap_or(0);
    let mut end = chars.len();
    let mut q: Option<char> = None;
    for (i, &c) in chars.iter().enumerate() {
        match q {
            Some(x) if c == x => q = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => q = Some(c),
            None if c == '#' => {
                end = i;
                break;
            }
            None => {}
        }
    }
    while end > start && chars[end - 1].is_whitespace() {
        end -= 1;
    }
    (start, end.max(start))
}

// a counting loop is shown as  loop 10
fn count_tip(mut d: Diag) -> Diag {
    if let Some((now, how)) = d.instead.as_ref().and_then(|l| counts::tip(l)) { d.instead = Some(now); d.fix = how; }
    d
}
fn instead(text: &str, d: &Diag) -> Option<String> {
    let squash = |t: &str| t.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
    if let Some(i) = &d.instead {
        return if squash(i) == squash(text) { None } else { Some(i.trim().to_string()) };
    }
    let sw = d.swap.as_ref()?;
    let (s, e) = find_hl(text, d)?;
    let chars: Vec<char> = text.chars().collect();
    // don't turn  int.inp  into  "int".inp
    if sw.starts_with('"') && chars.get(e).map_or(false, |c| *c == '.') {
        return None;
    }
    let line: String = chars[..s].iter().collect::<String>() + sw + &chars[e..].iter().collect::<String>();
    // a suggestion that only moves spaces around isn't a fix
    if squash(&line) == squash(text) {
        return None;
    }
    Some(line.trim().to_string())
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn GetStdHandle(n: u32) -> *mut std::ffi::c_void;
    fn GetConsoleMode(h: *mut std::ffi::c_void, m: *mut u32) -> i32;
    fn SetConsoleMode(h: *mut std::ffi::c_void, m: u32) -> i32;
}

#[cfg(not(windows))]
fn enable_vt() {}
#[cfg(windows)]
fn enable_vt() {
    unsafe {
        for n in [-11i32 as u32, -12i32 as u32] {
            let h = GetStdHandle(n);
            let mut m = 0u32;
            if GetConsoleMode(h, &mut m) != 0 {
                SetConsoleMode(h, m | 4);
            }
        }
    }
}

fn show(src: &str, ds: &[Diag], file: &str) {
    let ds: Vec<Diag> = ds.iter().cloned().map(count_tip).collect();
    let color = std::io::stderr().is_terminal();
    if color {
        enable_vt();
    }
    let (red, green, bold, dim, rst) = if color { ("\x1b[31m", "\x1b[32m", "\x1b[1m", "\x1b[2m", "\x1b[0m") } else { ("", "", "", "", "") };
    let lines: Vec<&str> = src.lines().collect();
    for d in &ds {
        let text = lines.get(d.line.wrapping_sub(1)).copied().unwrap_or("");
        let chars: Vec<char> = text.chars().collect();
        let (s, e) = span(text, d);
        let before: String = chars[..s].iter().collect();
        let mid: String = chars[s..e].iter().collect();
        let after: String = chars[e..].iter().collect();
        eprintln!("{red}{bold}Mistake on line {}{rst}", d.line);
        eprintln!("  {dim}{:>3} |{rst} {}{red}{bold}{}{rst}{}", d.line, before, mid, after);
        eprintln!("  {dim}    |{rst} {}{red}{bold}{}{rst}", " ".repeat(s), "^".repeat((e - s).max(1)));
        eprintln!("  {}", d.msg);
        if !d.fix.is_empty() {
            eprintln!("  {green}{bold}What to do:{rst} {}", d.fix);
        }
        if let Some(i) = instead(text, d) {
            eprintln!("  {green}{bold}Write this instead:{rst} {}", i);
        }
        eprintln!();
    }
    let n = ds.len();
    eprintln!("{red}{bold}{} mistake{} in {}{rst}", n, if n == 1 { "" } else { "s" }, file);
}

fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("{}u{:04x}", '\\', c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

// ---- what the editor needs: every function, thing and variable, with its kind and where it's made ----
struct TypeInfo {
    vars: HashMap<String, String>,
    params: HashMap<String, HashMap<String, String>>, // function -> input -> kind
    rets: HashMap<String, String>,
    parts: HashMap<String, Vec<String>>,
}
thread_local! {
    static TYPES: std::cell::RefCell<Option<TypeInfo>> = std::cell::RefCell::new(None);
}
fn outline_json(j: &Joined) -> String {
    let ti = TYPES.with(|t| t.borrow_mut().take());
    let jl = |v: &[String]| format!("[{}]", v.iter().map(|x| json_str(x)).collect::<Vec<_>>().join(","));
    let (mut funcs, mut things, mut vars) = (Vec::new(), Vec::new(), Vec::new());
    let mut seen_vars: HashSet<String> = HashSet::new();
    let mut parts_of: HashMap<String, Vec<String>> = HashMap::new();
    let mut doc: Vec<String> = Vec::new();
    let mut inside = false;
    for (i, raw) in j.src.lines().enumerate() {
        let (fi, l, _) = j.from.get(i).copied().unwrap_or((0, i + 1, i + 1));
        let t = raw.trim();
        let at = format!("\"file\":{},\"line\":{}", fi, l);
        if let Some(c) = t.strip_prefix('#') {
            doc.push(c.trim().to_string());
            continue;
        }
        let d = json_str(&doc.join("\n"));
        doc.clear();
        let low = t.to_lowercase();
        let low = low.strip_prefix("private ").unwrap_or(&low).to_string();
        let full = low.clone();
        let low = if low.starts_with("function ") || low.starts_with("remember ") || low.starts_with("thing ") { kinds::bare(&low) } else { low };
        // choices mood has happy, sad
        if let Some((name, rest)) = low.strip_prefix("choices ").and_then(|r| r.split_once(" has ")) {
            vars.push(format!("{{\"name\":{},\"type\":{},\"doc\":{},{}}}", json_str(name.trim()), json_str(&format!("choices: {}", rest.trim())), d, at));
            continue;
        }
        if let Some(rest) = low.strip_prefix("remember ").unwrap_or(&low).strip_prefix("function ") {
            let (head, body) = rest.split_once('=').unwrap_or((rest, ""));
            // ready-made values aren't inputs:  size or 12, topping or "cheese"
            let bare = head.split(',').map(|p| p.split_once(" or ").map_or(p, |x| x.0)).collect::<Vec<_>>().join(" ");
            let mut words = bare.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.')).filter(|w| !w.is_empty());
            let name = words.next().unwrap_or("").to_string();
            let mut params: Vec<String> = words.map(String::from).collect();
            if name.contains('.') {
                params.insert(0, "me".into());
            }
            let _ = &full;
            let known = ti.as_ref().and_then(|x| x.params.get(&name));
            let pt: Vec<String> = known.map(|k| params.iter().map(|p| k.get(p).cloned().unwrap_or_else(|| "a function".into())).collect()).unwrap_or_default();
            let rt = ti.as_ref().and_then(|x| x.rets.get(&name).cloned()).unwrap_or_default();
            funcs.push(format!("{{\"name\":{},\"params\":{},\"types\":{},\"returns\":{},\"doc\":{},{}}}", json_str(&name), jl(&params), jl(&pt), json_str(&rt), d, at));
            inside = body.trim().is_empty();
            continue;
        }
        if low.starts_with("end function") {
            inside = false;
            continue;
        }
        if let Some(rest) = low.strip_prefix("thing ") {
            if let Some((name, parts)) = rest.split_once(" has ") {
                // thing dog is a pet has tricks or 0   has the pet's parts too
                let (name, parent) = name.split_once(" is a").filter(|x| x.1.starts_with([' ', 'n'])).map_or((name.split(" is ").next().unwrap_or(name), ""), |(n, p)| (n, p.trim_start_matches('n').trim()));
                let parent = parent.split([' ', ',']).next().unwrap_or("");
                let name = name.trim().to_string();
                let mut all: Vec<String> = parts_of.get(parent).cloned().unwrap_or_default();
                all.extend(parts.split(',').map(|p| p.split_once(" or ").map_or(p, |x| x.0).trim().to_string()).filter(|p| !p.is_empty()));
                let parts = all;
                parts_of.insert(name.clone(), parts.clone());
                let pt = ti.as_ref().and_then(|x| x.parts.get(&name).cloned()).unwrap_or_default();
                things.push(format!("{{\"name\":{},\"parts\":{},\"types\":{},\"doc\":{},{}}}", json_str(&name), jl(&parts), jl(&pt), d, at));
            }
            continue;
        }
        if inside {
            continue;
        }
        let low = low.strip_prefix("fixed ").or(low.strip_prefix("live ").or(low.strip_prefix("saved ")).filter(|r| r.contains('=') && !r.starts_with('='))).unwrap_or(&low);
        // loop name in names
        let mut looped = low.split_whitespace().skip_while(|w| *w == "loop");
        let looped = match (low.starts_with("loop "), looped.next(), looped.next()) {
            (true, Some(n), Some("in" | "from")) => Some((n, "")),
            _ => None,
        };
        if let Some((name, _)) = looped.or_else(|| low.split_once('=')) {
            let name = name.trim();
            if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') && !reserved(name) && seen_vars.insert(name.to_string()) {
                let ty = ti.as_ref().and_then(|x| x.vars.get(name).cloned()).unwrap_or_default();
                vars.push(format!("{{\"name\":{},\"type\":{},\"doc\":{},{}}}", json_str(name), json_str(&ty), d, at));
            }
        }
    }
    let files: Vec<String> = j.paths.iter().map(|p| p.display().to_string().trim_start_matches(r"\\?\").to_string()).collect();
    let own = |n: &str| seen_vars.contains(n) || funcs.iter().any(|f: &String| f.starts_with(&format!("{{\"name\":{},", json_str(n))));
    let easy = lib_words().iter().filter(|w| !w.like.is_empty() && !own(&w.name) && builtin(&w.name).is_none()).map(|w| (w.name.as_str(), w.like.split(" -> ").next().unwrap()));
    let builtins: Vec<String> = all_builtins().filter(|b| !b.2.is_empty()).map(|b| (b.0, b.2)).chain(easy).map(|(n, ex)| format!("[{},{}]", json_str(n), json_str(ex))).collect();
    format!(
        "{{\"files\":{},\"functions\":[{}],\"things\":[{}],\"variables\":[{}],\"builtins\":[{}]}}",
        jl(&files),
        funcs.join(","),
        things.join(","),
        vars.join(","),
        builtins.join(",")
    )
}

fn to_json(src: &str, ds: &[Diag]) -> String {
    let ds: Vec<Diag> = ds.iter().cloned().map(count_tip).collect();
    let lines: Vec<&str> = src.lines().collect();
    let items: Vec<String> = ds
        .iter()
        .map(|d| {
            let text = lines.get(d.line.wrapping_sub(1)).copied().unwrap_or("");
            let (s, e) = span(text, d);
            // VS Code counts in UTF-16 units
            let u = |n: usize| -> usize { text.chars().take(n).map(|c| c.len_utf16()).sum() };
            format!(
                "{{\"line\":{},\"start\":{},\"end\":{},\"message\":{},\"fix\":{},\"instead\":{}}}",
                d.line,
                u(s),
                u(e.max(s + 1).min(text.chars().count().max(s + 1))),
                json_str(&d.msg),
                json_str(&d.fix),
                instead(text, d).map_or("null".to_string(), |i| json_str(&i))
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

// ----------------------------------------------------------------- command line

fn rustc() -> PathBuf {
    // only looking where it is: starting it to ask takes as long as making a small program
    let name = if cfg!(windows) { "rustc.exe" } else { "rustc" };
    if let Some(p) = std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(name)).find(|f| f.is_file())) { return p; }
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default();
    std::env::var("CARGO_HOME").map_or_else(|_| Path::new(&home).join(".cargo"), PathBuf::from).join("bin").join("rustc")
}
// the installer writes down which Rust it used when the usual one can't make programs here (rust.txt, next to Lakerek)
fn which_rust() -> Option<(&'static str, String)> {
    let t = std::fs::read_to_string(std::env::current_exe().ok()?.with_file_name("rust.txt")).ok()?;
    Some(("RUSTUP_TOOLCHAIN", t.trim_start_matches('\u{feff}').trim().to_string())).filter(|x| !x.1.is_empty() && std::env::var("RUSTUP_TOOLCHAIN").is_err())
}

const PY_LIB_FINDER: &str = "import sysconfig as s, os\nv = s.get_config_var\nc = []\nfor d in [v('LIBDIR'), os.path.join(v('LIBDIR') or '', v('MULTIARCH') or ''), v('PYTHONFRAMEWORKPREFIX')]:\n    for n in [v('INSTSONAME'), v('LDLIBRARY')]:\n        if d and n: c.append(os.path.join(d, n))\nprint(next((p for p in c if os.path.exists(p) and not p.endswith('.a')), ''))";

fn python_home() -> Result<String, String> {
    if !target_windows() {
        // Mac + Linux: the full path of Python's shared library
        for cmd in ["python3", "python"] {
            if let Ok(o) = Command::new(cmd).args(["-c", PY_LIB_FINDER]).output() {
                let p = String::from_utf8_lossy(&o.stdout).trim().to_string();
                if o.status.success() && !p.is_empty() {
                    return Ok(p);
                }
            }
        }
        return Err("This program uses `import`, which needs Python 3 with its shared library (libpython3).\nWhat to do: on Linux run  sudo apt install python3 libpython3-dev  ; on a Mac install Python from python.org.".to_string());
    }
    for (cmd, pre) in [("python", vec![]), ("py", vec!["-3"])] {
        let mut c = Command::new(cmd);
        c.args(pre).args(["-c", "import sys; print(sys.base_prefix)"]);
        if let Ok(o) = c.output() {
            if o.status.success() {
                return Ok(String::from_utf8_lossy(&o.stdout).trim().to_string());
            }
        }
    }
    Err("This program uses `import`, which needs Python.\nWhat to do: install Python from python.org (tick 'Add python.exe to PATH'), then try again.".to_string())
}

// the name to pip install, when it isn't the same as the import name
fn pip_name(m: &str) -> &str {
    match m {
        "cv2" => "opencv-python",
        "PIL" => "pillow",
        "sklearn" => "scikit-learn",
        "yaml" => "pyyaml",
        "bs4" => "beautifulsoup4",
        "dateutil" => "python-dateutil",
        "docx" => "python-docx",
        "serial" => "pyserial",
        "dotenv" => "python-dotenv",
        "Crypto" => "pycryptodome",
        "skimage" => "scikit-image",
        _ => m,
    }
}

fn imported_libs(src: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in src.lines() {
        let t = l.trim();
        if let Some(rest) = t.strip_prefix("import ") {
            if let Some(m) = rest.split_whitespace().next() {
                let root = m.split('.').next().unwrap_or(m).to_string();
                if !root.is_empty() && root.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !out.contains(&root) {
                    out.push(root);
                }
            }
        }
    }
    out
}

fn python_cmd() -> Option<(&'static str, Vec<&'static str>)> {
    let list: Vec<(&'static str, Vec<&'static str>)> = if cfg!(windows) { vec![("python", vec![]), ("py", vec!["-3"])] } else { vec![("python3", vec![]), ("python", vec![])] };
    for (cmd, pre) in list {
        if Command::new(cmd).args(&pre).arg("--version").output().map_or(false, |o| o.status.success()) {
            return Some((cmd, pre));
        }
    }
    None
}

// Libraries that aren't installed yet: ask, then pip install them.
fn offer_pip(src: &str) {
    let libs = imported_libs(src);
    let Some((cmd, pre)) = python_cmd() else { return };
    if libs.is_empty() {
        return;
    }
    let check = format!(
        "import importlib.util\nfor m in {:?}:\n    if importlib.util.find_spec(m) is None: print(m)",
        libs
    );
    let Ok(o) = Command::new(cmd).args(&pre).args(["-c", &check]).output() else { return };
    let missing: Vec<String> = String::from_utf8_lossy(&o.stdout).lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    if missing.is_empty() {
        return;
    }
    let names: Vec<&str> = missing.iter().map(|m| pip_name(m)).collect();
    if !std::io::stdin().is_terminal() {
        eprintln!("Python library not installed: {}. Run:  pip install {}", missing.join(", "), names.join(" "));
        return;
    }
    print!("Your program imports {}, which isn't installed yet.\nInstall it now with:  pip install {}   (y/n) ", missing.join(", "), names.join(" "));
    let _ = std::io::Write::flush(&mut std::io::stdout());
    let mut ans = String::new();
    let _ = std::io::stdin().read_line(&mut ans);
    if !ans.trim().to_lowercase().starts_with('y') {
        return;
    }
    let _ = Command::new(cmd).args(&pre).args(["-m", "pip", "install"]).args(&names).status();
}

const PAGE_CSS: &str = include_str!("page.css");
const APP_JS: &str = include_str!("app.js");
thread_local! {
    static APP: std::cell::RefCell<Option<(String, String)>> = std::cell::RefCell::new(None); // app "name" "icon.png"
    static OWN_LOOKS: std::cell::RefCell<String> = std::cell::RefCell::new(String::new()); // look ".card" in the page itself
    static STYLES: std::cell::RefCell<Vec<String>> = std::cell::RefCell::new(Vec::new()); // style "/look.css"
    static DRAWINGS: std::cell::RefCell<Vec<String>> = std::cell::RefCell::new(Vec::new()); // drawing "icons/cart.svg"
}
// how big a .png is, like 512x512
fn picture_size(p: &Path) -> String {
    match std::fs::read(p) {
        Ok(b) if b.len() > 24 && b.starts_with(b"\x89PNG") => format!("{}x{}", u32::from_be_bytes([b[16], b[17], b[18], b[19]]), u32::from_be_bytes([b[20], b[21], b[22], b[23]])),
        _ => "any".to_string(),
    }
}
// opens the finished page in the browser, like the exe opens its own window
fn open_page(p: &Path) {
    if std::env::var("LAKEREK_NO_OPEN").is_ok() {
        return;
    }
    let p = std::fs::canonicalize(p).unwrap_or(p.to_path_buf());
    let p = p.to_string_lossy().trim_start_matches(r"\\?\").to_string();
    let _ = if cfg!(windows) { Command::new("explorer").arg(&p).spawn() } else if cfg!(target_os = "macos") { Command::new("open").arg(&p).spawn() } else { Command::new("xdg-open").arg(&p).spawn() };
}
// image "ship.png": the pictures a game draws go inside its page, so it's still one file to send to a friend
fn with_pictures(js: &str, dir: &Path) -> (String, Vec<String>) {
    let (mut pics, mut gone): (Vec<(String, String)>, Vec<String>) = (Vec::new(), Vec::new());
    for word in ["x_image(", "x_image_turned(", "x_image_frame(", "x_play_file(", "x_music("] {
        for (i, _) in js.match_indices(word) {
            // x_image(12, "ship.png", ...
            let Some(name) = js[i + word.len()..].split_once(", \"").filter(|x| !x.0.is_empty() && x.0.bytes().all(|b| b.is_ascii_digit())).and_then(|x| x.1.split('"').next()) else { continue };
            if name.is_empty() || name.contains(['\\', ':']) || name.starts_with("//") || pics.iter().any(|p| p.0 == name) || gone.iter().any(|g| g == name) {
                continue;
            }
            let end = name.rsplit('.').next().unwrap_or("").to_lowercase();
            let kind = match end.as_str() { "png" => "png", "jpg" | "jpeg" => "jpeg", "webp" => "webp", "gif" => "gif", "svg" => "svg+xml", "mp3" => "mpeg", "wav" => "wav", "ogg" => "ogg", "m4a" => "mp4", _ => continue };
            let group = if ["mpeg", "wav", "ogg", "mp4"].contains(&kind) { "audio" } else { "image" };
            match std::fs::read(dir.join(name.trim_start_matches('/'))) {
                Ok(b) if b.len() <= 4 << 20 => pics.push((name.to_string(), format!("data:{}/{};base64,{}", group, kind, live::base64(&b)))),
                Ok(_) => {} // too big to carry along: it's read from its file
                Err(_) => gone.push(name.to_string()),
            }
        }
    }
    if pics.is_empty() {
        return (js.to_string(), gone);
    }
    let all: Vec<String> = pics.iter().map(|(n, d)| format!("{}: \"{}\"", json_str(n), d)).collect();
    // LIVE has to stay the first line of the program
    (js.replacen('\n', &format!("\nglobalThis.$PICS = {{ {} }};\n", all.join(", ")), 1), gone)
}
// style "looks/card.lak" in a page that's one file: what it says goes inside, in front of the looks in the page itself
fn gather_looks(path: &Path) -> Result<(), String> {
    let mut css = String::new();
    for f in STYLES.with(|s| s.borrow().clone()).iter().filter(|f| f.ends_with(".lak")) {
        css.push_str(&looks::read(&path.parent().unwrap_or(Path::new(".")).join(f.trim_start_matches('/')))?);
    }
    OWN_LOOKS.with(|l| l.borrow_mut().insert_str(0, &css));
    Ok(())
}
fn web_page(title: &str, js: &str) -> String {
    let own = OWN_LOOKS.with(|l| std::mem::take(&mut *l.borrow_mut())).replace("</", "<\\/");
    let t = title.replace('&', "&amp;").replace('<', "&lt;");
    // stop text inside the program from closing the <script> tag early
    let js = js.replace("</", "<\\/");
    let run = runtime_for(&[&js]);
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{t}</title>\n<style>\nbody{{margin:0;background:#141414;color:#eee;font:15px/1.5 Consolas,'Cascadia Mono',monospace;display:flex;flex-direction:column;align-items:center;min-height:100vh}}\ncanvas[hidden]{{display:none!important}}\ncanvas{{display:block;margin:16px 0 0;outline:none;max-width:100vw;touch-action:none}}\n#out{{white-space:pre-wrap;word-break:break-word;width:min(900px,94vw);margin:16px 0}}\n#out input{{font:inherit;background:#222;color:#fff;border:1px solid #555;border-radius:4px;padding:2px 6px;width:min(420px,70vw)}}\n#out .err{{color:#ff6b6b;font-weight:bold}}\n#out .fix{{color:#4ade80;font-weight:bold}}\n#out .dim{{color:#888}}\n{PAGE_CSS}\n/*OWN*/{own}</style>\n</head>\n<body>\n<canvas id=\"lak-canvas\" hidden tabindex=\"0\"></canvas>\n<div id=\"out\"></div>\n<script>\n{run}\n</script>\n<script>\n{js}</script>\n</body>\n</html>\n"
    )
}

fn native(code: &str, rs: &Path, exe: &Path) -> Result<(), String> {
    native_as(code, rs, exe, &[])
}
fn native_as(code: &str, rs: &Path, exe: &Path, more: &[&str]) -> Result<(), String> {
    // the ready-made code a program doesn't use is left out first, so Rust has less to read
    let less = if std::env::var("LAKEREK_WHOLE").is_ok() { code.to_string() } else { slim::slim(code) };
    std::fs::write(rs, &less).map_err(|e| format!("Couldn't write {}: {}", rs.display(), e))?;
    if let Ok(p) = std::env::var("LAKEREK_KEEP_RUST") { let _ = std::fs::write(format!("{}.less", p), &less); let _ = std::fs::write(p, code); } // to look at what was made
    let make = || Command::new(rustc())
        .envs(which_rust())
        .args(if code.contains("catch_unwind") { vec![] } else { vec!["-C", "panic=abort"] })
        .args(["--edition", "2021", "-O", "-C", "strip=symbols", "--crate-name", "lakerek_program"])
        .args(more)
        .arg("-o")
        .arg(exe)
        .arg(rs)
        .output()
        .map_err(|_| "Lakerek needs Rust to make programs, and it isn't here.\nWhat to do: run Lakerek's installer again. It gets Rust for you. Or get it from https://rustup.rs".to_string());
    let mut out = make()?;
    if !out.status.success() && less != code {
        if std::env::var("LAKEREK_STRICT").is_ok() { eprintln!("SLIM {}", String::from_utf8_lossy(&out.stderr)); }
        std::fs::write(rs, code).map_err(|e| format!("Couldn't write {}: {}", rs.display(), e))?;
        out = make()?;
    }
    let mut code = code.to_string();
    while !out.status.success() {
        // the quicker way didn't fit this program: use the one before it, and at last the plain one
        if let Some(plain) = quick::plain(&code) {
            if std::env::var("LAKEREK_STRICT").is_ok() { eprintln!("QUICK {}", String::from_utf8_lossy(&out.stderr)); }
            code = plain.clone();
            std::fs::write(rs, plain).map_err(|e| format!("Couldn't write {}: {}", rs.display(), e))?;
            out = make()?;
        } else { break; }
    }
    if !out.status.success() {
        // a mistake in a .rs file of the program's own
        let said = String::from_utf8_lossy(&out.stderr).to_string();
        let same = |t: &str| t.replace('\\', "/");
        let own = native::FILES.with(|f| f.borrow().iter().filter(|x| x.lang == "rs").map(|x| same(x.path.display().to_string().trim_start_matches(r"\\?\"))).find(|p| said.lines().any(|l| l.trim_start().starts_with("-->") && same(l).contains(p.as_str()))));
        if let Some(p) = own {
            return Err(format!("There's a mistake in {}:\n\n{}", p, said.trim()));
        }
        return Err(format!(
            "Lakerek made a mistake turning your program into machine code (this is a Lakerek bug, not yours).\n{}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(())
}

fn hash(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for byte in VERSION.bytes().chain(s.bytes()) {
        h ^= byte as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

// ---- import "enemies.lak": that file's lines go where the import line was ----
struct Joined {
    src: String,
    from: Vec<(usize, usize, usize)>, // per line: which file, its line there, the main-file line it hangs off
    files: Vec<String>,
    paths: Vec<PathBuf>, // the full path of each file (the main file's may be empty)
}
fn lak_import(l: &str) -> Option<String> {
    let r = split_comment(l).0.trim().strip_prefix("import")?.trim();
    let quoted = r.len() >= 2 && ((r.starts_with('"') && r.ends_with('"')) || (r.starts_with('\'') && r.ends_with('\'')));
    if quoted { Some(r[1..r.len() - 1].to_string()) } else { None }
}
fn join_files(path: &Path, src: &str) -> Result<Joined, Diag> {
    let mut j = Joined { src: String::new(), from: Vec::new(), files: vec![path.display().to_string()], paths: vec![PathBuf::new()] };
    native::reset();
    let mut lines = Vec::new();
    let mut seen = vec![std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())];
    let dir = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    add_file(&dir, src, 0, None, &mut j, &mut lines, &mut seen)?;
    keep_private(&mut lines, &j)?;
    j.src = lines.join("\n");
    // import "proof" switches on needs, promise, always, prove...
    PROOF_ON.with(|p| p.set(j.files.iter().skip(1).any(|f| f.trim_end_matches(".lak") == "proof")));
    Ok(j)
}
// private function helper x = ...      private rate = 18      private thing node has ...
// Only the file it's in can use it. Two files can each have a private `helper`, and nobody notices
fn keep_private(lines: &mut [String], j: &Joined) -> Result<(), Diag> {
    let mut mine: Vec<(usize, String, usize)> = Vec::new(); // its file, its name, its line
    for (i, l) in lines.iter_mut().enumerate() {
        let t = l.trim_start();
        let Some(r) = t.strip_prefix("private ") else { continue };
        let r = r.trim_start();
        let rest = ["function ", "thing ", "fixed ", "interface ", "remember function "].iter().find_map(|w| r.strip_prefix(w)).unwrap_or(r);
        let name: String = rest.trim_start().chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        let after = rest.trim_start()[name.len()..].trim_start();
        if name.is_empty() || rest.len() == r.len() && !after.starts_with('=') && !after.starts_with("as ") {
            continue; // `private` is a name of its own here
        }
        if after.starts_with('.') {
            return Err(dg(j.from[i].2, "A thing's function can't be private yet.", format!("make it a function of its own, like:  private function {}_{} me =", name, after[1..].split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or(""))).hl("private").stop());
        }
        let ind = l[..l.len() - t.len()].to_string();
        let now = format!("{}{}", ind, r);
        *l = now;
        mine.push((j.from[i].0, name.to_lowercase(), i));
    }
    for (n, (file, name, at)) in mine.iter().enumerate() {
        let uses = |l: &str| { let mut w = Vec::new(); free_words(&lex(l, 1).unwrap_or_default(), &mut w); w.iter().any(|x| x == name) };
        // the other files: one with its own of that name is fine
        let makes = |f: usize| mine.iter().any(|m| m.0 == f && m.1 == *name) || lines.iter().enumerate().any(|(i, l)| j.from[i].0 == f && (l.trim_start().strip_prefix("function ").or_else(|| l.trim_start().strip_prefix("thing ")).unwrap_or(l.trim_start()).to_lowercase().strip_prefix(name.as_str()).map_or(false, |r| l.contains("function ") || r.trim_start().starts_with('=') || l.contains("thing "))));
        for f in 0..j.files.len() {
            if f == *file || makes(f) {
                continue;
            }
            if let Some(i) = (0..lines.len()).find(|i| j.from[*i].0 == f && uses(&lines[*i])) {
                let home = Path::new(&j.files[*file]).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                return Err(dg(j.from[i].2, format!("`{}` is private: only {} can use it.", name, home), format!("use something else from {}, or take the word `private` off its line there.", home)).hl(name));
            }
        }
        if j.files.len() > 1 {
            let new = format!("{}{}{}b", name, MARK, 900 + n);
            for i in 0..lines.len() {
                if j.from[i].0 == *file {
                    lines[i] = fix::rename_in(&lines[i], name, &new, true);
                }
            }
        }
        let _ = at;
    }
    Ok(())
}
fn add_file(dir: &Path, src: &str, fi: usize, main_line: Option<usize>, j: &mut Joined, lines: &mut Vec<String>, seen: &mut Vec<PathBuf>) -> Result<(), Diag> {
    for (i, l) in src.lines().enumerate() {
        let ml = main_line.unwrap_or(i + 1);
        lines.push(String::new());
        j.from.push((fi, i + 1, ml));
        let Some(name) = lak_import(l) else {
            *lines.last_mut().unwrap() = l.to_string();
            continue;
        };
        // a file in another language
        if let Some(lang) = native::lang_of(&name) {
            let here = if dir.as_os_str().is_empty() { PathBuf::from(".") } else { dir.to_path_buf() };
            let Ok(p) = std::fs::canonicalize(here.join(&name)) else {
                return Err(dg(ml, format!("I can't find the file \"{}\".", name), "put it next to this program, or check its name.").hl(&name).stop());
            };
            if !seen.contains(&p) {
                seen.push(p.clone());
                native::add(p, lang, ml)?;
            }
            continue;
        }
        let Some(p) = find_lak(dir, &name) else {
            // import "framee.lak"   next to a frame.lak
            let bare = name.trim_end_matches(".lak").to_lowercase();
            let near = std::fs::read_dir(if dir.as_os_str().is_empty() { Path::new(".") } else { dir }).into_iter().flatten().flatten().map(|f| f.file_name().to_string_lossy().to_string())
                .filter_map(|f| f.strip_suffix(".lak").map(String::from)).filter(|f| lev(&f.to_lowercase(), &bare) <= 1 + (bare.len() > 6) as usize && bare.len() > 2).min_by_key(|f| (lev(&f.to_lowercase(), &bare), f.clone()));
            if let Some(f) = near {
                let f = if name.ends_with(".lak") { f + ".lak" } else { f };
                return Err(dg(ml, format!("I can't find a Lakerek file or package called \"{}\".", name), format!("did you mean \"{}\"? It's in the same folder.", f)).hl(&name).swap(&f));
            }
            return Err(dg(ml, format!("I can't find a Lakerek file or package called \"{}\".", name), format!("put {}.lak next to this file, or get the package:  lakerek get <link>", name.trim_end_matches(".lak"))).hl(&name));
        };
        let c = std::fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
        let swapped = fix::SWAP.with(|s| s.borrow().as_ref().filter(|s| s.0 == c).map(|s| s.1.clone()));
        let text = swapped.or_else(|| read_code(&p)).ok_or_else(|| dg(ml, format!("I can't open \"{}\".", p.display()), "check the file isn't open in another program.").hl(&name))?;
        if seen.contains(&c) {
            continue; // each file is only added once
        }
        seen.push(c.clone());
        j.files.push(name.clone());
        j.paths.push(c);
        let nfi = j.files.len() - 1;
        let sub = p.parent().map(|x| x.to_path_buf()).unwrap_or_default();
        add_file(&sub, &text, nfi, Some(ml), j, lines, seen)?;
    }
    Ok(())
}
// import "name": a file next to this one, then packages/name/ here or in a folder above, then the packages that come with Lakerek
fn find_lak(dir: &Path, name: &str) -> Option<PathBuf> {
    let dir = if dir.as_os_str().is_empty() { std::env::current_dir().ok()? } else { dir.to_path_buf() };
    let dir = std::fs::canonicalize(&dir).unwrap_or(dir);
    let p = dir.join(name);
    if p.is_file() {
        return Some(p);
    }
    let base = name.trim_end_matches(".lak").to_string();
    let p = dir.join(format!("{}.lak", base));
    if p.is_file() {
        return Some(p);
    }
    let mut d = Some(dir.as_path());
    while let Some(x) = d {
        for f in [format!("{}.lak", base), "main.lak".to_string()] {
            let p = x.join("packages").join(&base).join(f);
            if p.is_file() {
                return Some(p);
            }
        }
        d = x.parent();
    }
    let p = std::env::current_exe().ok()?.parent()?.join("packages").join(format!("{}.lak", base));
    if p.is_file() { Some(p) } else { None }
}

// lakerek get <link or folder>: put a package in ./packages, and remember it in packages/list.txt
fn get_packages(from: Option<&str>) -> Result<i32, String> {
    let dir = PathBuf::from("packages");
    let list_path = dir.join("list.txt");
    let saved: Vec<String> = std::fs::read_to_string(&list_path).unwrap_or_default().lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    let wanted: Vec<String> = match from {
        Some(f) => vec![f.to_string()],
        None => saved.clone(),
    };
    if wanted.is_empty() {
        println!("Nothing to get. Give a link or a folder, like:\n  lakerek get https://github.com/someone/maths\n  lakerek get ../my_tools");
        return Ok(1);
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("I couldn't make the packages folder: {}", e))?;
    let mut bad = 0;
    for w in &wanted {
        // a plain name: look it up in the index
        let looked;
        let w = if !Path::new(w).exists() && !w.contains('/') && !w.contains('\\') {
            match package_index().into_iter().find(|p| p.0 == w.to_lowercase()) {
                Some((n, from, _)) if from == "built in" => {
                    println!("{} comes with Lakerek, so there's nothing to get. Just write:  import \"{}\"", n, n);
                    continue;
                }
                Some((_, from, _)) => {
                    looked = from;
                    &looked
                }
                None => {
                    println!("There's no package called \"{}\". Look for one with:  lakerek search {}", w, w);
                    bad += 1;
                    continue;
                }
            }
        } else {
            w
        };
        // https://github.com/someone/maths@v1.2   is one version of it
        let whole = w;
        let (w, version) = packs::split_version(w);
        let w = &w;
        let name = w.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(w).trim_end_matches(".git").to_lowercase();
        let dest = dir.join(&name);
        if dest.exists() {
            if from.is_some() {
                println!("You already have \"{}\". To get it again, delete the folder packages/{} first.", name, name);
            }
            continue;
        }
        let local = Path::new(w);
        let held = packs::read(&dir).into_iter().find(|l| l.name == name);
        let mut commit = String::from("folder");
        let ok = if local.is_dir() {
            copy_dir(local, &dest).map_err(|e| format!("I couldn't copy {}: {}", w, e))?;
            true
        } else if ["http://", "https://", "git@", "ssh://", "file://"].iter().any(|x| w.starts_with(x)) {
            // the locked commit when there is one, unless they ask for another version
            let at = version.clone().or_else(|| held.as_ref().filter(|_| from.is_none()).and_then(|l| l.version.split_whitespace().last().map(String::from)).filter(|v| v.len() == 40));
            match packs::clone(w, at.as_deref(), &dest)? {
                Some(c) => {
                    commit = if let Some(v) = version.as_ref().filter(|v| **v != c) { format!("{} {}", v, c) } else { c };
                    true
                }
                None => false,
            }
        } else {
            println!("I can't find a folder or link called \"{}\".", w);
            false
        };
        if !ok {
            bad += 1;
            continue;
        }
        let _ = std::fs::remove_dir_all(dest.join(".git"));
        let print = packs::fingerprint(&dest).map_err(|e| e.to_string())?;
        if let Some(l) = held.filter(|l| from.is_none() && l.print != print) {
            // it was only just put there, so it can go again
            let _ = std::fs::remove_dir_all(&dest);
            println!("{} isn't the copy this program was made with, so I didn't keep it.\nWhat to do: if the new one is right, get it by its link:  lakerek get {}", name, l.from);
            bad += 1;
            continue;
        }
        let mut locks: Vec<packs::Lock> = packs::read(&dir).into_iter().filter(|l| l.name != name).collect();
        locks.push(packs::Lock { name: name.clone(), from: w.clone(), version: commit.clone(), print });
        packs::write(&dir, &locks)?;
        if !dest.join(format!("{}.lak", name)).is_file() && !dest.join("main.lak").is_file() {
            println!("Note: packages/{} has no {}.lak or main.lak, so import \"{}\" won't find it.", name, name, name);
        }
        if !saved.contains(whole) {
            // one line for each package: a new version takes the old one's place
            let mut all: Vec<String> = std::fs::read_to_string(&list_path).unwrap_or_default().lines().filter(|l| packs::split_version(l.trim()).0 != *w).map(String::from).collect();
            all.push(whole.clone());
            let _ = std::fs::write(&list_path, all.join("\n") + "\n");
        }
        println!("Got {}. Use it with:  import \"{}\"", name, name);
    }
    Ok(if bad > 0 { 1 } else { 0 })
}
fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let p = e.path();
        if p.file_name().map_or(false, |n| n == ".git") {
            continue;
        }
        if p.is_dir() { copy_dir(&p, &to.join(e.file_name()))? } else { std::fs::copy(&p, to.join(e.file_name())).map(|_| ())? }
    }
    Ok(())
}
// the package index: <lakerek folder>/packages/index.txt, plus an online one if packages/index-url.txt has a link
// each line:  name | where to get it | what it does
fn package_index() -> Vec<(String, String, String)> {
    let dir = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("packages"))).unwrap_or_default();
    let mut text = std::fs::read_to_string(dir.join("index.txt")).unwrap_or_default();
    if let Ok(url) = std::fs::read_to_string(dir.join("index-url.txt")) {
        let url = url.trim();
        if !url.is_empty() {
            if let Ok(o) = Command::new("curl").args(["-sfL", "--max-time", "8", url]).output() {
                if o.status.success() {
                    text.push('\n');
                    text.push_str(&String::from_utf8_lossy(&o.stdout));
                }
            }
        }
    }
    let mut out: Vec<(String, String, String)> = Vec::new();
    for l in text.lines().map(|l| l.trim()).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let p: Vec<&str> = l.splitn(3, '|').map(|x| x.trim()).collect();
        if p.len() == 3 && !out.iter().any(|o| o.0 == p[0].to_lowercase()) {
            out.push((p[0].to_lowercase(), p[1].to_string(), p[2].to_string()));
        }
    }
    out
}
// lakerek search games
fn search_packages(word: &str) -> i32 {
    let w = word.to_lowercase();
    let hits: Vec<_> = package_index().into_iter().filter(|p| w.is_empty() || p.0.contains(&w) || p.2.to_lowercase().contains(&w)).collect();
    if hits.is_empty() {
        println!("No packages match \"{}\". See them all with:  lakerek search", word);
        return 1;
    }
    for (n, from, what) in &hits {
        let how = if from == "built in" { format!("import \"{}\"", n) } else { format!("lakerek get {}", n) };
        println!("  {:<12} {}\n  {:<12} \x1b[2m{}\x1b[0m", n, what, "", how);
    }
    0
}

// lakerek packages: what you can import
fn list_packages() -> i32 {
    let about = |p: &Path| std::fs::read_to_string(p).ok().and_then(|t| t.lines().next().map(|l| l.trim_start_matches('#').trim().to_string())).unwrap_or_default();
    println!("Packages in this folder (packages/):");
    let mut any = false;
    if let Ok(rd) = std::fs::read_dir("packages") {
        for e in rd.flatten().filter(|e| e.path().is_dir()) {
            let n = e.file_name().to_string_lossy().to_string();
            let f = [e.path().join(format!("{}.lak", n)), e.path().join("main.lak")].into_iter().find(|p| p.is_file());
            println!("  {:<12} {}", n, f.map(|f| about(&f)).unwrap_or_default());
            any = true;
        }
    }
    if !any {
        println!("  (none yet: get one with  lakerek get <link or folder>)");
    }
    println!("\nPackages that come with Lakerek:");
    if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("packages"))) {
        let mut fs: Vec<PathBuf> = std::fs::read_dir(d).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.extension().map_or(false, |x| x == "lak")).collect()).unwrap_or_default();
        fs.sort();
        for f in fs {
            println!("  {:<12} {}", f.file_stem().unwrap().to_string_lossy(), about(&f));
        }
    }
    println!("\nUse one with:  import \"name\"");
    0
}

// mistakes in an imported file are shown on the import line, with the file's name and line
fn remap(ds: Vec<Diag>, j: &Joined) -> Vec<Diag> {
    // "... on line 961" or "after line 12" inside the words means a line of everything joined together, so it's put right too
    let inner = |s: &str| {
        let mut out = String::new();
        for (i, p) in s.split(" line ").enumerate() {
            if i == 0 {
                out.push_str(p);
                continue;
            }
            let n = p.chars().take_while(|c| c.is_ascii_digit()).count();
            match p[..n].parse::<usize>().ok().and_then(|x| j.from.get(x.wrapping_sub(1))) {
                Some(&(fi, l, _)) if fi == 0 => out.push_str(&format!(" line {}{}", l, &p[n..])),
                Some(&(fi, l, _)) => out.push_str(&format!(" line {} of {}{}", l, j.files[fi], &p[n..])),
                None => out.push_str(&format!(" line {}", p)),
            }
        }
        out
    };
    ds.into_iter()
        .map(|mut d| {
            d.msg = inner(&d.msg);
            d.fix = inner(&d.fix);
            if let Some(&(fi, l, ml)) = j.from.get(d.line.wrapping_sub(1)) {
                if fi == 0 {
                    d.line = l;
                } else {
                    d.msg = format!("In {}, line {}: {}", j.files[fi], l, d.msg);
                    d.line = ml;
                    d.hl = None;
                    d.swap = None;
                    d.instead = None;
                }
            }
            d
        })
        .collect()
}
fn where_table(j: &Joined, js: bool) -> String {
    let w: Vec<String> = j.from.iter().map(|&(fi, l, _)| format!("{:?}", if fi == 0 { format!("line {}", l) } else { format!("line {} of {}", l, j.files[fi]) })).collect();
    if js { format!("const WHERE = [{}];", w.join(", ")) } else { format!("static WHERE: &[&str] = &[{}];", w.join(", ")) }
}

// ---- lakerek format: tidy spacing and indenting, never changing what the program does ----
// splits a line into its code and the rest (a # comment); strings stay as they are
fn fmt_code(code: &str) -> String {
    let c: Vec<char> = code.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        if matches!(ch, '"' | '\'' | '“' | '”' | '‘' | '’') {
            let close = closers(ch, &c[i + 1..]);
            out.push(ch);
            i += 1;
            while i < c.len() && !close.contains(&c[i]) {
                out.push(c[i]);
                i += 1;
            }
            if i < c.len() {
                out.push(c[i]);
                i += 1;
            }
            continue;
        }
        if ch.is_whitespace() {
            while i < c.len() && c[i].is_whitespace() {
                i += 1;
            }
            if !out.is_empty() && !out.ends_with(' ') && !out.ends_with('(') && i < c.len() && !matches!(c[i], ',' | ')') {
                out.push(' ');
            }
            continue;
        }
        if ch == ',' {
            while out.ends_with(' ') {
                out.pop();
            }
            out.push_str(", ");
            i += 1;
            while i < c.len() && c[i].is_whitespace() {
                i += 1;
            }
            continue;
        }
        // a lone = gets a space each side (not <=, >=, != or ==)
        // score += 5 keeps its two signs together
        if ch == '=' && matches!(out.chars().last(), Some('+' | '-' | '*' | '/')) {
            let op = out.pop().unwrap();
            out = format!("{} {}= ", out.trim_end(), op);
            i += 1;
            while i < c.len() && c[i].is_whitespace() {
                i += 1;
            }
            continue;
        }
        if ch == '=' && !matches!(out.chars().last(), Some('<' | '>' | '!' | '=')) && c.get(i + 1) != Some(&'=') {
            while out.ends_with(' ') {
                out.pop();
            }
            out.push_str(" = ");
            i += 1;
            while i < c.len() && c[i].is_whitespace() {
                i += 1;
            }
            continue;
        }
        out.push(ch);
        i += 1;
    }
    out.trim_end().to_string()
}
// what ends a text that starts with ch. “Curly” marks inside a text with straight ones are just part of it
fn closers(ch: char, after: &[char]) -> &'static [char] {
    match ch {
        '"' if after.contains(&'"') => &['"'],
        '\'' if after.contains(&'\'') => &['\''],
        '"' | '“' | '”' => &['"', '“', '”'],
        _ => &['\'', '‘', '’'],
    }
}
fn jsonish(t: &str) -> bool {
    let t = t.trim();
    t.starts_with("{\"") || t.starts_with("[{\"") || t.starts_with("[\"") || t.starts_with("{ \"") || t.starts_with("[ {")
}
// "one\ntwo"  has a new line in it, and \t is a tab. In a place on a computer they're part of a name:  "C:\notes\today.txt"
fn new_lines(t: String) -> String {
    // JSON in ' ' has its own  \"  and  \n
    if t.starts_with(['[', '{']) && t.contains("\"") && t.replace("\\\"", "").contains('"') && jsonish(&t) {
        return t;
    }
    let t = if t.contains("\\\"") || t.contains("\\'") { t.replace("\\\"", "\"").replace("\\'", "'") } else { t };
    if !t.contains("\\n") && !t.contains("\\t") {
        return t;
    }
    let c: Vec<char> = t.chars().collect();
    // C:\new   but not   Total:\t5
    let disk = (1..c.len().saturating_sub(1)).any(|i| c[i] == ':' && c[i + 1] == '\\' && c[i - 1].is_ascii_alphabetic() && (i == 1 || !c[i - 2].is_alphanumeric()));
    let path = disk || t.starts_with("\\\\") || t.starts_with(".\\") || !t.contains(' ') && {
        let end = t.rsplit('\\').next().unwrap_or("");
        end.split_once('.').map_or(false, |(a, z)| a.len() > 1 && (2..5).contains(&z.len()) && z.chars().all(|c| c.is_ascii_alphanumeric())) && !t.contains(['{', '<', ',', ':'])
    };
    if path {
        return t;
    }
    // "a\\nb" is a \ and an n
    let mut out = String::with_capacity(t.len());
    let mut i = 0;
    while i < c.len() {
        match (c[i], c.get(i + 1), c.get(i + 2)) {
            ('\\', Some('\\'), Some(x @ ('n' | 't'))) => { out.push('\\'); out.push(*x); i += 3; }
            ('\\', Some('n'), _) => { out.push('\n'); i += 2; }
            ('\\', Some('t'), _) => { out.push('\t'); i += 2; }
            (x, _, _) => { out.push(x); i += 1; }
        }
    }
    out
}
// "Names: {join(names, ", ")}!"   The text goes on after a quote mark that's inside the brackets of a { }.
// Gives where the text that starts after `from` ends. "{go(" + x + ")}" is still three pieces
fn text_end(c: &[char], from: usize, close: &[char]) -> usize {
    let (mut i, mut hole, mut deep, mut said) = (from, None::<usize>, 0i32, false);
    while i < c.len() {
        let ch = c[i];
        // "He said \"hi\" to me"     but  "C:\photos\"  ends there
        // and so does  "photos\" + name   or a text that's only  "\"
        let slash = close.contains(&ch) && i > from && c[i - 1] == '\\' && c[i + 1..].contains(&ch) && (said || {
            let next = c[i + 1..].iter().find(|x| !x.is_whitespace());
            c[from..i].iter().rev().take_while(|x| **x == '\\').count() == 1
                && !matches!(next, Some(',' | ')' | '+' | ']' | ':' | '=' | '#'))
                && !c[from..i].windows(2).any(|w| w == [':', '\\'])
        });
        if slash {
            said = true;
        } else if close.contains(&ch) {
            // {name or "friend"}   {if n > 1 then "many" else "one"}
            let before = |h: usize| c[h + 1..i].iter().collect::<String>().trim_end().to_lowercase();
            let inside = hole.map_or(false, |h| c.get(h + 1).map_or(false, |x| x.is_alphabetic()) && (deep > 0 || ["[", " then", " else", " or", " is", " has", " with", " by", " of", " contains", " in", "=", "+"].iter().any(|w| before(h).ends_with(w))));
            let z = (i + 1..c.len()).find(|k| close.contains(&c[*k])).filter(|z| {
                let mid: String = c[i + 1..*z].iter().collect();
                let m = mid.trim();
                let glue = m.len() > 2 && m.starts_with(['+', ',']) && m.ends_with(['+', ',']);
                // the brackets and the { } have to finish in this same text
                let mut d = deep;
                let end = if deep == 0 { Some(0) } else { c[*z + 1..].iter().position(|x| { d += matches!(x, '(' | '{') as i32 - matches!(x, ')' | '}') as i32; d == 0 }) };
                let done = end.and_then(|e| c[z + 1 + e..].iter().position(|x| *x == '}').map(|p| z + 1 + e + p));
                !glue && done.map_or(false, |d| c[d..].iter().any(|x| close.contains(x)))
            });
            match (inside, z) {
                (true, Some(z)) => i = z,
                _ => return i,
            }
        } else if ch == '{' && !(hole.is_some() && deep >= 0 && c[i..].iter().filter(|x| **x == '}').count() > 1) {
            hole = Some(i);
            deep = 0;
        } else if ch == '{' {
            deep += 1; // "{length of {a + b}}"
        } else if ch == '}' {
            if deep > 0 { deep -= 1 } else { hole = None }
        } else if hole.is_some() {
            deep += (ch == '(') as i32 - (ch == ')') as i32;
        }
        i += 1;
    }
    i
}
// where the code part of a line ends (a # outside strings starts a comment)
fn split_comment(l: &str) -> (&str, &str) {
    let mut q: Option<&[char]> = None;
    let rest: Vec<char> = l.chars().collect();
    let mut end = 0;
    for (n, (i, ch)) in l.char_indices().enumerate() {
        match q {
            Some(c) if n >= end && c.contains(&ch) => q = None,
            Some(_) => {}
            None if matches!(ch, '"' | '“' | '”' | '\'' | '‘' | '’') => {
                let c = closers(ch, &rest[n + 1..]);
                end = text_end(&rest, n + 1, c);
                q = Some(c);
            }
            None if ch == '#' => return (&l[..i], &l[i..]),
            None => {}
        }
    }
    (l, "")
}
fn uses_item(e: &Expr) -> bool {
    let mut yes = false;
    prove::walk(e, &mut |x| yes |= matches!(x, Expr::Var(n) if n == "item"));
    yes
}
// is there a comma outside brackets and strings? (`if x, print(x)` is a one-line if)
// tag "div.box"  goes around the lines under it.  tag "p" "words"  and  tag "br"  are finished on their own line
fn tag_opens(t: &[Tok]) -> bool {
    let (2, Some(Tok::Str(s) | Tok::Tpl(s))) = (t.len(), t.get(1)) else { return false };
    let name = s.split(['.', '#', '[', ' ']).next().unwrap_or("");
    !["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"].contains(&name)
}
// "Hi {name}!"  is  "Hi " + name + "!"
fn leaves<'a>(e: &'a Expr, out: &mut Vec<&'a Expr>) {
    match e {
        Expr::Bin("+", a, b) => {
            leaves(a, out);
            leaves(b, out);
        }
        e => out.push(e),
    }
}
fn top_comma(code: &str) -> bool {
    let (mut depth, mut q) = (0i32, None::<char>);
    for ch in code.chars() {
        match q {
            Some(c) if ch == c => q = None,
            Some(_) => {}
            None => match ch {
                '"' | '\'' => q = Some(ch),
                '(' | '[' => depth += 1,
                ')' | ']' => depth -= 1,
                ',' if depth == 0 => return true,
                _ => {}
            },
        }
    }
    false
}
fn format_src(src: &str) -> String {
    if looks::only_looks(src) { looks::neat(src) } else { looks::neat_around(src, format_program) }
}
fn format_program(src: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut depth: usize = 0;
    let mut blank = 0;
    let paged = src.lines().any(|l| { let l = l.trim().to_lowercase(); l == "page" || l == "end page" || l.starts_with("page \"") || l.starts_with("page '") });
    let mut in_long = false;
    // lines that carry on from the one above, because a bracket is still open. They keep the shape the writer gave them
    let all: Vec<String> = src.lines().map(String::from).collect();
    let carry = easy::groups(&all);
    let lead = |l: &str| l.len() - l.trim_start().len();
    let mut moved = 0i32;
    for (i, raw) in src.lines().enumerate() {
        if let Some((a, z)) = carry.iter().find(|(a, z)| i > *a && i <= *z) {
            let flat = raw.trim().is_empty() || (*a + 1..=*z).all(|k| lead(&all[k]) <= lead(&all[*a]) || all[k].trim().is_empty()) && !raw.trim_start().starts_with([')', ']']);
            let want = lead(raw) as i32 + moved + if flat { 2 } else { 0 };
            out.push(if raw.trim().is_empty() { String::new() } else { format!("{}{}", " ".repeat(want.max(0) as usize), raw.trim()) });
            blank = 0;
            continue;
        }
        let marks = raw.matches("\"\"\"").count();
        if in_long || marks == 1 {
            out.push(if in_long { raw.to_string() } else { format!("{}{}", "  ".repeat(depth), raw.trim()) });
            in_long ^= marks == 1;
            blank = 0;
            continue;
        }
        let line = raw.trim();
        if line.is_empty() {
            blank += 1;
            if blank == 1 && !out.is_empty() {
                out.push(String::new());
            }
            continue;
        }
        blank = 0;
        let (code, comment) = split_comment(line);
        let mut tidy = fmt_code(code);
        // only keep the tidied line if it means exactly the same thing
        // (a -1  is only different from  a - 1  when drawing in 3D)
        let same = |c: &str| {
            let t = lex(c, i + 1).ok()?;
            let draw = t.iter().any(|x| x.id().map_or(false, |w| WIN_SOFT.contains(&w) || w == "camera" || shape_arity(w).is_some()));
            Some(t.into_iter().map(|x| if !draw && matches!(x, Tok::Sym("-n")) { Tok::Sym("-") } else { x }).collect::<Vec<_>>())
        };
        if same(&tidy) != same(code) || lex(code, i + 1).is_err() {
            tidy = code.trim_end().to_string();
        }
        let low = tidy.to_lowercase();
        let first = low.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("");
        let mid = low.starts_with("if it fails") || first == "else" || first == "is" || first == "otherwise" || low.trim() == "always";
        let closes = first == "end";
        let opens = match first {
            _ if mid => false,
            "tag" if paged => lex(&tidy, i + 1).map_or(false, |t| tag_opens(&t)),
            w if paged && PAGE_BLOCKS.contains(&w) && !["=", ".", "[", "+", "-", "*", "/"].iter().any(|s| low[w.len()..].trim_start().starts_with(s)) => !(matches!(w, "button" | "on") && top_comma(&tidy) || w == "button" && lex(&tidy, i + 1).map_or(false, |t| goes_to(&t).is_some())),
            "if" | "loop" | "unless" => {
                // if a > 3 then print(a)      (the `then` of an  if a then b else c  inside it doesn't count)
                let t = lex(&tidy, i + 1).unwrap_or_default();
                let then = first != "loop" && t.len() > 1 && t[1..t.len() - 1].iter().filter(|x| x.id() == Some("then")).count() > t[1..].iter().filter(|x| x.id() == Some("if")).count();
                !top_comma(&tidy) && !then
            }
            "every" => !top_comma(&tidy) && low.contains(" second"),
            "check" | "try" => true,
            "test" => low.trim_start_matches("test").trim().starts_with('"'),
            "when" => low.contains(['"', '\'']),
            "function" | "remember" if first == "function" || low[8..].trim_start().starts_with("function ") => {
                let (c, _) = split_comment(&tidy);
                let mut d = 0i32;
                let mut rest = None;
                let cs: Vec<char> = c.chars().collect();
                for (k, ch) in cs.iter().enumerate() {
                    match ch {
                        '(' => d += 1,
                        ')' => d -= 1,
                        '=' if d == 0 && cs.get(k + 1) != Some(&'=') && !matches!(cs.get(k.wrapping_sub(1)), Some('<' | '>' | '!' | '=')) => {
                            rest = Some(cs[k + 1..].iter().collect::<String>());
                            break;
                        }
                        _ => {}
                    }
                }
                rest.map_or(false, |r| r.trim().is_empty())
            }
            _ => false,
        };
        if closes {
            depth = depth.saturating_sub(1);
        }
        let ind = if mid { depth.saturating_sub(1) } else { depth };
        let mut text = tidy;
        if !comment.is_empty() {
            // keep the writer's own gap before a comment (so lined-up comments stay lined up), at least 2 spaces
            let gap = (code.len() - code.trim_end().len()).max(2);
            text = if text.is_empty() { comment.to_string() } else { format!("{}{}{}", text, " ".repeat(gap), comment) };
        }
        out.push(format!("{}{}", "  ".repeat(ind), text));
        moved = ind as i32 * 2 - lead(raw) as i32;
        if opens {
            depth += 1;
        }
    }
    while out.last().map_or(false, |l| l.is_empty()) {
        out.pop();
    }
    out.join("\n") + "\n"
}

// a program saved by Notepad can start with hidden marks, or keep two bytes for every letter
fn read_code(p: &Path) -> Option<String> {
    let b = std::fs::read(p).ok()?;
    let wide = |f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| f([c[0], c[1]])).collect::<Vec<_>>());
    match b.get(..3) {
        Some([0xFF, 0xFE, _]) => Some(wide(u16::from_le_bytes)),
        Some([0xFE, 0xFF, _]) => Some(wide(u16::from_be_bytes)),
        Some([0xEF, 0xBB, 0xBF]) => String::from_utf8(b[3..].to_vec()).ok(),
        _ => String::from_utf8(b).ok(),
    }
}
fn read_src(file: &str) -> Result<(PathBuf, String), String> {
    if file == "-" {
        let mut s = String::new();
        std::io::stdin().read_to_string(&mut s).map_err(|e| e.to_string())?;
        return Ok((PathBuf::from("program.lak"), s));
    }
    let mut p = PathBuf::from(file);
    if !p.exists() && p.extension().is_none() {
        p.set_extension("lak");
    }
    let src = read_code(&p).ok_or_else(|| if p.is_file() { format!("I can't read `{}`: it doesn't hold plain words. Save it as a text file (UTF-8).", file) } else { format!("I can't find the file `{}`.", file) })?;
    Ok((p, src))
}

const USAGE: &str = "Lakerek 4.2.1

  lakerek play              write and run programs in your browser, with lessons (or: lakerek play file.lak)
  lakerek run   file.lak    check, compile and run it (words after the file go to args())
  lakerek build file.lak    make file.exe you can share
  lakerek library file.lak  its functions for C, C++, C#, Rust, Go, Java, JavaScript, TypeScript and Python programs
  lakerek convert shop.py   turn a Python, JavaScript or TypeScript program, or a CSS file, into Lakerek
  lakerek docs file.lak     a page that says what each function takes and gives, from the notes above them
  lakerek share file.lak    let people on your wifi join a program with `live` values
  lakerek web   file.lak    make file.html that runs in any browser
  lakerek web   folder      make a website from every page in the folder
  lakerek run   folder      try that website on this computer. It changes when you save
  lakerek cloud file.lak    try your server program in a pretend cloud on this computer
  lakerek publish file.lak  put it on the internet, so your computer can be off (free, on Cloudflare)
  lakerek files file.lak folder --server https://...   its pages and pictures in a folder, for another web host like Firebase
  lakerek secret file.lak NAME   give the online program a password that only it can read
  lakerek debug file.lak    run it one line at a time
  lakerek editor            help for your code editor: mistakes, suggestions, renaming (editors start this themselves)
  lakerek debugger          lets your code editor stop a program at any line (editors start this themselves)
  lakerek test  file.lak    run its test blocks (--report results.xml writes them down for a build server)
  lakerek test  file.lak --cover   how much of it the tests ran (--need 80 stops a build below 80%, --lcov lines.info for other tools)
  lakerek audit file.lak    what it can touch, where its parts come from, and what isn't safe (--sbom parts.json lists its parts)
  lakerek prove file.lak    prove the promises in it (import \"proof\")
  lakerek ship  file.lak    everything Docker, Kubernetes, Amazon and Azure need to run it, in a folder
  lakerek format file.lak   tidy its spacing and indenting
  lakerek check file.lak    only look for mistakes (--sarif found.sarif lists them for GitHub and other code checkers)
  lakerek explain file.lak  what it does, line by line, in plain English (or one line: lakerek explain file.lak 12)
  lakerek undo  file.lak    put a program back to how it was before its last fix
  lakerek fix   file.lak    put the mistakes in it right for you
  lakerek check folder      every program in a folder at once (also: test, fix, undo and format)
  lakerek get <link>        get a package, or one version of it with @v1.2 at the end (or: lakerek get  to get every package in packages/list.txt)
  lakerek get check         are the packages still exactly the locked copies? (get lock: lock them as they are)
  lakerek packages          list the packages you can import
  lakerek search <word>     find a package in the package index
  lakerek words             what words there are (lakerek words money  shows the ones about money)
  lakerek new mygame game   start a new folder: program, page, shop, orders, server, company or game
  lakerek watch file.lak    run it again every time you save
  lakerek time  file.lak    run it and say how long it took
  lakerek file.lak          same as run";

fn run_cmd(args: &[String]) -> Result<i32, String> {
    // lakerek test shop --report results.xml:  what a build server reads (the JUnit way, from Java)
    if let Some(k) = args.iter().position(|a| a == "--report").filter(|_| args.first().map_or(false, |a| a == "test")) {
        let Some(out) = args.get(k + 1) else {
            println!("Say where the report goes, like:  lakerek test shop.lak --report results.xml");
            return Ok(1);
        };
        let list = std::env::temp_dir().join(format!("lakerek-report-{}.txt", std::process::id()));
        std::fs::write(&list, "").map_err(|e| e.to_string())?;
        std::env::set_var("LAKEREK_REPORT", &list);
        let rest: Vec<String> = args.iter().enumerate().filter(|(i, _)| *i != k && *i != k + 1).map(|x| x.1.clone()).collect();
        let code = run_cmd(&rest)?;
        let got = std::fs::read_to_string(&list).unwrap_or_default();
        let _ = std::fs::remove_file(&list);
        tools::report(&got, Path::new(out), rest.get(1).map_or("tests", |x| x.as_str()), code)?;
        println!("The report is in {}", out);
        return Ok(code);
    }
    if args.first().map_or(false, |a| a == "test") && args.iter().any(|a| a == "--cover") { return trust::cover(args); }
    if args.first().map_or(false, |a| a == "check") && args.iter().any(|a| a == "--sarif") { return trust::sarif(args); }
    if args.first().map_or(false, |a| a == "audit") { return trust::audit(args); }
    let all_args = args.to_vec();
    let json = args.iter().any(|a| a == "--json");
    let outline = args.iter().any(|a| a == "--outline");
    let args: Vec<&String> = args.iter().filter(|a| *a != "--json" && *a != "--outline").collect();
    match args.as_slice() {
        [c] if matches!(c.as_str(), "editor" | "lsp") => return Ok(lsp::serve()),
        [c] if c.as_str() == "debugger" => return Ok(dap::serve()),
        [c] if c.as_str() == "get" => return get_packages(None),
        [c] if c.as_str() == "packages" => return Ok(list_packages()),
        [c] if c.as_str() == "search" => return Ok(search_packages("")),
        [c, f] if c.as_str() == "search" => return Ok(search_packages(f)),
        [c, f] if c.as_str() == "get" && f.as_str() == "check" => return packs::check(),
        [c, f] if c.as_str() == "get" && f.as_str() == "lock" => return packs::lock_now(),
        [c, f] if c.as_str() == "get" => return get_packages(Some(f.as_str())),
        [c] if c.as_str() == "words" => return Ok(tools::words(None)),
        [c, w @ ..] if c.as_str() == "words" => return Ok(tools::words(Some(&w.iter().map(|x| x.as_str()).collect::<Vec<_>>().join("_")))),
        [c, n] if c.as_str() == "new" => return tools::new(n, None),
        [c, n, k] if c.as_str() == "new" => return tools::new(n, Some(k.as_str())),
        [c, w @ ..] if c.as_str() == "watch" => return tools::watch(w),
        [c, f] if c.as_str() == "convert" => return convert::run(f, None),
        [c, f, to] if c.as_str() == "convert" => return convert::run(f, Some(to.as_str())),
        _ => {}
    }
    // lakerek run mysite: the whole website, on this computer
    if let [c, d] = args.as_slice() {
        if c.as_str() == "run" && Path::new(d.as_str()).is_dir() {
            return site::host(Path::new(d.as_str()), &open_link);
        }
    }
    // anything after the file goes to the program itself, which reads it with args()
    let mut given: Vec<String> = vec![];
    let mut args = args;
    let file_at = if args.first().map_or(false, |a| a.ends_with(".lak")) { 0 } else { 1 };
    if args.len() > file_at + 1 && (file_at == 0 || args[0] == "run" || args[0] == "debug") {
        given = args.split_off(file_at + 1).into_iter().cloned().collect();
    }
    let mut extra: Vec<String> = vec![];
    if args.len() > 2 && matches!(args[0].as_str(), "cloud" | "publish" | "secret" | "files" | "explain" | "plain") {
        extra = args.split_off(2).into_iter().cloned().collect();
    }
    if args.len() == 2 && matches!(args[0].as_str(), "check" | "test" | "fix" | "undo" | "format") && Path::new(args[1].as_str()).is_dir() {
        return folder::go(args[0], Path::new(args[1].as_str()));
    }
    if args.len() >= 2 && args[0] == "web" && Path::new(args[1]).is_dir() {
        // lakerek web site --from http://localhost:8080   asks that server while filling the pages in
        let from = args.iter().position(|a| *a == "--from").and_then(|k| args.get(k + 1)).map(|s| s.as_str());
        return site::run(Path::new(args[1]), from);
    }
    let (cmd, file) = match args.as_slice() {
        [c] if c.as_str() == "play" => return play::host(None, &words_json(), &json_str, &open_link),
        [c, f] if c.as_str() == "play" => {
            let p = PathBuf::from(f.as_str());
            let p = if p.extension().is_none() { p.with_extension("lak") } else { p };
            if p.extension().map_or(true, |e| e != "lak") {
                return Err(format!("`{}` isn't a Lakerek file. Its name should end in .lak", f));
            }
            return play::host(Some(p), &words_json(), &json_str, &open_link);
        }
        [c, f] => (c.as_str(), f.as_str()),
        [f] if !matches!(f.as_str(), "help" | "--help" | "-h" | "version" | "--version") => ("run", f.as_str()),
        _ => {
            println!("{}", USAGE);
            return Ok(0);
        }
    };
    if cmd == "fix" {
        return fix::run(file);
    }
    if cmd == "undo" {
        return fix::undo(file);
    }
    if cmd == "plain" {
        return plain::run(file, extra.first().map_or(false, |x| x == "all"));
    }
    if cmd == "format" {
        let (path, src) = read_src(file)?;
        let tidy = format_src(&src);
        if file == "-" {
            print!("{}", tidy);
        } else if tidy == src.replace("\r\n", "\n") {
            println!("{} is already tidy.", path.display());
        } else {
            std::fs::write(&path, &tidy).map_err(|e| format!("I couldn't save {}: {}", path.display(), e))?;
            println!("Tidied {}", path.display());
        }
        return Ok(0);
    }
    if matches!(cmd, "cloud" | "publish" | "secret" | "files") {
        let (path, main_src) = read_src(file)?;
        return cloud::run(cmd, &path, &main_src, extra);
    }
    if !matches!(cmd, "explain" | "docs" | "run" | "build" | "library" | "check" | "rust" | "web" | "js" | "debug" | "test" | "prove" | "time" | "share" | "ship" | "play-make" | "play-watch") {
        println!("{}", USAGE);
        return Ok(1);
    }
    let (path, main_src) = read_src(file)?;
    // a file with only looks in it
    if looks::only_looks(&main_src) && !main_src.lines().any(|l| l.starts_with("page ")) {
        let wrong = looks::to_css(&main_src.replace("\r\n", "\n")).err();
        if json {
            let all = to_json(&main_src, &wrong.into_iter().collect::<Vec<_>>());
            println!("{}", if outline { format!("{{\"mistakes\":{},\"outline\":null}}", all) } else { all });
            return Ok(0);
        }
        if let Some(d) = wrong {
            show(&main_src, &[d], &path.display().to_string());
            return Ok(1);
        }
        println!("No mistakes found in {}", path.display());
        if cmd != "check" {
            println!("This file says how pages look. To use it, write this in a page:  style \"{}\"", path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
        }
        return Ok(0);
    }
    *PROGRAM.lock().unwrap_or_else(|e| e.into_inner()) = path.file_stem().map(|s| s.to_string_lossy().to_string()).filter(|s| s != "-").unwrap_or_default();
    if cmd == "ship" {
        std::env::set_var("LAKEREK_TARGET", "linux"); // what's inside a container is always Linux
    }
    let testing = cmd == "test";
    let timing = cmd == "time";
    if cmd == "library" || cmd == "docs" {
        library::ON.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    let cmd = if timing {
        "run"
    } else if cmd == "play-watch" {
        WATCH_MODE.store(true, std::sync::atomic::Ordering::Relaxed);
        "play-make"
    } else if cmd == "debug" {
        DEBUG_MODE.store(true, std::sync::atomic::Ordering::Relaxed);
        "run"
    } else if testing {
        TEST_MODE.store(true, std::sync::atomic::Ordering::Relaxed);
        if std::env::var("LAKEREK_COVER_LIST").is_ok() { trust::COVER.store(true, std::sync::atomic::Ordering::Relaxed); }
        "run"
    } else {
        cmd
    };
    let joined = match join_files(&path, &main_src) {
        Ok(j) => j,
        Err(d) => {
            if json && outline {
                println!("{{\"mistakes\":{},\"outline\":null}}", to_json(&main_src, &[d]));
                return Ok(0);
            }
            if json {
                println!("{}", to_json(&main_src, &[d]));
                return Ok(0);
            }
            show(&main_src, &[d], &path.display().to_string());
            return fix::offer(&path, &main_src, &all_args);
        }
    };
    let src = joined.src.clone();
    if cmd == "prove" {
        REPORT.with(|r| *r.borrow_mut() = Some(prove::Report::default()));
    }
    let clock = std::time::Instant::now();
    let (diags, compiled) = check_all(&src);
    let diags = remap(diags, &joined);
    let (diags, compiled) = match if diags.is_empty() && !matches!(cmd, "prove" | "explain") { trust::strict(&main_src, look::all(&main_src, &joined)) } else { vec![] } {
        slips if slips.is_empty() => (diags, compiled),
        slips => (slips, None),
    };
    if cmd == "prove" {
        let rep = REPORT.with(|r| r.borrow_mut().take()).unwrap_or_default();
        if rep.items.is_empty() && diags.is_empty() {
            println!("There's nothing to prove in {}.\nWhat to do: write  import \"proof\"  at the top, then put a  promise  line in a function. See TUTORIAL.md, lesson 13.", path.display());
            return Ok(1);
        }
        if !rep.items.is_empty() {
            show_report(&rep, &joined, &path.display().to_string(), clock.elapsed().as_secs_f64());
        }
        if !diags.is_empty() {
            println!();
            show(&main_src, &diags, &path.display().to_string());
            return fix::offer(&path, &main_src, &all_args);
        }
        return Ok(0);
    }
    if cmd == "explain" {
        if !diags.is_empty() {
            show(&main_src, &diags, &path.display().to_string());
            println!("A program can only be explained when it has no mistakes.");
            return fix::offer(&path, &main_src, &all_args);
        }
        print!("{}", explain::explain(&main_src.lines().map(|l| { let t = l.trim_start(); match t.strip_prefix("private ").filter(|r| !r.trim_start().starts_with('=')) { Some(r) => format!("{}{}", &l[..l.len() - t.len()], r), None => l.to_string() } }).collect::<Vec<_>>().join("\n"), extra.first().and_then(|n| n.parse().ok()), &path.file_name().unwrap_or_default().to_string_lossy()));
        return Ok(0);
    }
    let many = joined.files.len() > 1;
    if diags.is_empty() && matches!(cmd, "build" | "web" | "run") && std::io::IsTerminal::is_terminal(&std::io::stderr()) {
        look::show(&look::all(&main_src, &joined));
    }
    // for the playground: the mistakes on one line, then the finished page
    if cmd == "play-make" {
        let page = if diags.is_empty() { live_html(&joined.src, "Your program", &joined).map_err(|d| remap(vec![d], &joined)) } else { Err(diags) };
        match page {
            Ok(h) => print!("{}\n{}", to_json(&main_src, &look::all(&main_src, &joined)).replace("{\"line\"", "{\"note\":true,\"line\""), h.replacen("window.LAK_ROOM = true;\n", "", 1).replacen("<canvas id=", &format!("<script id=\"spy\">{}</script>\n<canvas id=", include_str!("play_spy.js")), 1)),
            Err(ds) => println!("{}", to_json(&main_src, &ds)),
        }
        return Ok(0);
    }
    // a shared program runs in browsers, so it can only use what they can do
    let diags = if cmd == "check" && diags.is_empty() && LIVE_ON.with(|l| l.get()) { live_html(&joined.src, "", &joined).err().map_or(vec![], |d| remap(vec![d], &joined)) } else { diags };
    if cmd == "check" {
        if json && outline {
            let notes = if diags.is_empty() { look::all(&main_src, &joined) } else { vec![] };
            println!("{{\"mistakes\":{},\"notes\":{},\"outline\":{}}}", to_json(&main_src, &diags), to_json(&main_src, &notes), outline_json(&joined));
            return Ok(0);
        }
        if json {
            println!("{}", to_json(&main_src, &diags));
            return Ok(0);
        }
        if diags.is_empty() {
            println!("No mistakes found in {}", path.display());
            look::show(&look::all(&main_src, &joined));
            return Ok(0);
        }
        show(&main_src, &diags, &path.display().to_string());
        return fix::offer(&path, &main_src, &all_args);
    }
    if cmd == "docs" {
        if !diags.is_empty() {
            show(&main_src, &diags, &path.display().to_string());
            return Ok(1);
        }
        return tools::docs(&path, &main_src);
    }
    // a program with a `page` lives in the browser
    let live = LIVE_ON.with(|l| l.get());
    if live || page_on() || browser_on() {
        dap::page();
    }
    if live && matches!(cmd, "run" | "build" | "share") && !testing {
        return live_cmd(cmd, &path, &main_src, diags, compiled.is_some(), &joined);
    }
    if cmd == "share" {
        if !diags.is_empty() {
            show(&main_src, &diags, &path.display().to_string());
            return fix::offer(&path, &main_src, &all_args);
        }
        println!("Nothing in {} is shared yet.\nWhat to do: write `live` in front of a variable that everyone should see, like:  live scores = []", path.display());
        return Ok(1);
    }
    let paged = (page_on() || browser_on()) && !testing && (cmd == "run" || cmd == "build");
    if cmd == "web" || cmd == "js" || paged {
        if compiled.is_none() {
            show(&main_src, &diags, &path.display().to_string());
            return fix::offer(&path, &main_src, &all_args);
        }
        let (mut js, uses_py) = match compile_to(&src, true) {
            Ok(c) => c,
            Err(d) => {
                show(&main_src, &remap(vec![d], &joined), &path.display().to_string());
                return fix::offer(&path, &main_src, &all_args);
            }
        };
        js = js.replacen("/*PROOF*/", &guards(true), 1);
        if many {
            js = js.replacen("const WHERE = [];", &where_table(&joined, true), 1);
        }
        if cmd == "js" {
            println!("{}", js);
            return Ok(0);
        }
        let title = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Lakerek".into());
        js = js.replace("file: $FILE", &format!("file: {:?}", title));
        let (with, gone) = with_pictures(&js, path.parent().unwrap_or(Path::new(".")));
        js = with;
        for g in gone {
            println!("I can't find the file \"{}\", so the game will stop when it gets to it. Put it next to {}.", g, path.display());
        }
        gather_looks(&path)?;
        let mut page = web_page(&title, &js);
        let html = path.with_extension("html");
        if let Some((name, icon)) = APP.with(|a| a.borrow().clone()) {
            // what a phone or computer needs to put the page on the home screen
            page = page.replacen("</title>", &format!("</title>\n<link rel=\"icon\" href=\"{}\">", icon.replace('&', "&amp;").replace('"', "&quot;")), 1);
            let kind = if icon.ends_with(".svg") { "image/svg+xml" } else if icon.ends_with(".webp") { "image/webp" } else { "image/png" };
            let size = if icon.ends_with(".svg") { "any".to_string() } else { picture_size(&path.with_file_name(&icon)) };
            let start = if title == "index" { "./".to_string() } else { format!("{}.html", title) };
            let q = |t: &str| format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\""));
            let info = format!("{{\n  \"name\": {}, \"short_name\": {},\n  \"start_url\": {}, \"scope\": \"./\", \"display\": \"standalone\",\n  \"background_color\": \"#171513\", \"theme_color\": \"#171513\",\n  \"icons\": [{{ \"src\": {}, \"sizes\": {}, \"type\": {} }}]\n}}\n", q(&name), q(&name), q(&start), q(&icon), q(&size), q(kind));
            for (end, text) in [("webmanifest", info.as_str()), ("app.js", APP_JS)] {
                let f = path.with_extension(end);
                std::fs::write(&f, text).map_err(|e| format!("Couldn't write {}: {}", f.display(), e))?;
            }
        }
        std::fs::write(&html, page).map_err(|e| format!("Couldn't write {}: {}", html.display(), e))?;
        println!("Made {}  (open it in any browser)", html.display());
        if cmd == "run" {
            open_page(&html);
        }
        if uses_py {
            println!("It uses Python, so the page needs internet the first time it opens, to load Python.");
        }
        return Ok(0);
    }
    let (mut code, uses_py) = match compiled {
        Some(c) => c,
        None => {
            show(&main_src, &diags, &path.display().to_string());
            return fix::offer(&path, &main_src, &all_args);
        }
    };
    if many {
        code = code.replacen("static WHERE: &[&str] = &[];", &where_table(&joined, false), 1);
    }
    if testing && std::env::var("LAKEREK_COVER_LIST").is_ok() {
        code = trust::table(&code);
    }
    if testing {
        code = code.replacen("    run(&mut g);\n", "    let code = run_tests(&mut g);\n    flush_out();\n    std::process::exit(code);\n", 1);
    }
    if uses_py && cmd != "rust" {
        code = code.replace("\"__LAKEREK_PY_HOME__\"", &format!("{:?}", python_home()?));
        offer_pip(&src);
    }
    code = dap::dress(code, &joined, &path);
    match cmd {
        "ship" => {
            if uses_py {
                println!("{} uses Python, and `lakerek ship` can't pack Python yet.\nWhat to do: take out the Python import, or ask Python over the internet with  fetch", path.display());
                return Ok(1);
            }
            if code.contains("fn w_window(") {
                println!("{} opens a window, and a server in a cloud doesn't have a screen.\nWhat to do: make it a page instead:  lakerek web {}", path.display(), file);
                return Ok(1);
            }
            let lines: Vec<(usize, Vec<Tok>)> = src.lines().enumerate().filter_map(|(i, l)| lex(l, i + 1).ok().map(|t| (i + 1, t))).collect();
            ship::make(&path, &lines, &code, code.contains("const KEEP_FILE"), &work::WRITTEN.with(|w| w.borrow().clone()))
        }
        "run" => {
            let dir = std::env::temp_dir().join("lakerek-cache");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let h = format!("{:016x}", hash(&code));
            let exe = dir.join(format!("{}{}", h, std::env::consts::EXE_SUFFIX));
            if !exe.exists() {
                // made under a name of its own first, so two Lakereks that run the same program at once don't get in each other's way
                let mine = dir.join(format!("{}-{}", h, std::process::id()));
                let made = mine.with_extension("tmp.exe");
                native(&code, &mine.with_extension("rs"), &made)?;
                let _ = std::fs::remove_file(mine.with_extension("rs"));
                if std::fs::rename(&made, &exe).is_err() {
                    let _ = std::fs::remove_file(&made);
                    if !exe.exists() { return Err(format!("Couldn't write {}.", exe.display())); }
                }
            }
            let began = std::time::Instant::now();
            let ran = std::env::temp_dir().join(format!("lakerek-ran-{}.txt", std::process::id()));
            let mut go = Command::new(&exe);
            go.args(&given).env("LAKEREK_FILE", path.display().to_string());
            if testing && std::env::var("LAKEREK_COVER_LIST").is_ok() { go.env("LAKEREK_COVER", &ran); }
            let st = child::run(&mut go).map_err(|e| e.to_string())?;
            if let (true, Ok(list), Ok(got)) = (testing, std::env::var("LAKEREK_COVER_LIST"), std::fs::read_to_string(&ran)) {
                let _ = std::fs::remove_file(&ran);
                trust::keep(&got, &list, &joined, &path);
            }
            if timing {
                println!("\nIt ran for {:.3} seconds. (Getting it ready took {:.3}.)", began.elapsed().as_secs_f64(), (began - clock).as_secs_f64());
            }
            Ok(st.code().unwrap_or(1))
        }
        "library" => {
            let (js, _) = compile_to(&src, true).map_err(|d| d.msg)?;
            let mut js = js.replacen("/*PROOF*/", &guards(true), 1);
            if many {
                js = js.replacen("const WHERE = [];", &where_table(&joined, true), 1);
            }
            library::make(&path, &main_src, &code, &js)
        }
        "build" => {
            let exe = path.with_extension(std::env::consts::EXE_EXTENSION);
            let rs = std::env::temp_dir().join(format!("lakerek-{:016x}-{}.rs", hash(&code), std::process::id()));
            native(&code, &rs, &exe)?;
            let _ = std::fs::remove_file(&rs);
            println!("Made {}", exe.display());
            Ok(0)
        }
        _ => {
            println!("{}", code);
            Ok(0)
        }
    }
}

// the page of a shared program, with everything it needs inside
fn live_html(src: &str, title: &str, j: &Joined) -> Result<String, Diag> {
    let (js, _) = compile_to(src, true)?;
    let mut js = js.replacen("/*PROOF*/", &guards(true), 1);
    if j.files.len() > 1 {
        js = js.replacen("const WHERE = [];", &where_table(j, true), 1);
    }
    Ok(web_page(title, &format!("window.LAK_ROOM = true;\n{}", js)))
}
fn live_cmd(cmd: &str, path: &Path, main_src: &str, diags: Vec<Diag>, fine: bool, joined: &Joined) -> Result<i32, String> {
    let shown = path.display().to_string();
    let title = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Lakerek".into());
    let html = match if fine { live_html(&joined.src, &title, joined).map_err(|d| remap(vec![d], joined)) } else { Err(diags) } {
        Ok(h) => h,
        Err(ds) => {
            show(main_src, &ds, &shown);
            return Ok(1);
        }
    };
    if cmd == "build" {
        // a copy of Lakerek with the page stuck on the end: it runs on PCs without Lakerek or Rust
        let me = std::env::current_exe().and_then(std::fs::read).map_err(|e| e.to_string())?;
        let exe = path.with_extension(std::env::consts::EXE_EXTENSION);
        let mut out = me;
        out.extend_from_slice(html.as_bytes());
        out.extend_from_slice(&(html.len() as u64).to_le_bytes());
        out.extend_from_slice(PACK_MARK);
        std::fs::write(&exe, out).map_err(|e| format!("Couldn't write {}: {}", exe.display(), e))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755));
        }
        println!("Made {}  (it needs nothing else installed)\nOpen it to use it on this computer. To let your wifi join:  {} share", exe.display(), exe.display());
        return Ok(0);
    }
    // save the file again and every open page gets the new version
    let files: Vec<PathBuf> = std::iter::once(path.to_path_buf()).chain(joined.paths.iter().skip(1).cloned()).collect();
    let stamp = move || files.iter().map(|f| std::fs::metadata(f).and_then(|m| m.modified()).ok()).collect::<Vec<_>>();
    let mut last = stamp();
    let (p, t) = (path.to_path_buf(), title.clone());
    let again = move || {
        let now = stamp();
        if now == last {
            return None;
        }
        last = now;
        let src = read_code(&p)?;
        let tried = join_files(&p, &src).map_err(|d| vec![d]).and_then(|j| {
            let (ds, code) = check_all(&j.src);
            if code.is_none() || !LIVE_ON.with(|l| l.get()) { Err(remap(ds, &j)) } else { live_html(&j.src, &t, &j).map_err(|d| remap(vec![d], &j)) }
        });
        match tried {
            Ok(h) => {
                println!("Updated. Every open page has the new version.");
                Some(h)
            }
            Err(ds) => {
                show(&src, &ds, &p.display().to_string());
                None
            }
        }
    };
    let folder = std::fs::canonicalize(path).ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_else(|| PathBuf::from("."));
    live::host(html, path.with_extension("saved"), &folder, cmd == "share", &format!("lakerek share {}", shown), &open_link, Some(Box::new(again)))
}
// a program made with  lakerek build : Lakerek itself, then the page, how long the page is, and this mark
const PACK_MARK: &[u8] = b"\0LAKEREK-APP-1\0";
fn run_packed() -> Option<i32> {
    use std::io::{Read, Seek, SeekFrom};
    let exe = std::env::current_exe().ok()?;
    let mut f = std::fs::File::open(&exe).ok()?;
    let end = f.seek(SeekFrom::End(-(PACK_MARK.len() as i64 + 8))).ok()?;
    let mut tail = Vec::new();
    f.read_to_end(&mut tail).ok()?;
    if &tail[8..] != PACK_MARK {
        return None;
    }
    let n = u64::from_le_bytes(tail[..8].try_into().ok()?);
    f.seek(SeekFrom::Start(end.checked_sub(n)?)).ok()?;
    let mut html = String::new();
    f.take(n).read_to_string(&mut html).ok()?;
    enable_vt();
    let share = std::env::args().nth(1).as_deref() == Some("share");
    let folder = exe.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    Some(live::host(html, exe.with_extension("saved"), &folder, share, &format!("{} share", exe.file_name().unwrap_or_default().to_string_lossy()), &open_link, None).unwrap_or_else(|e| {
        eprintln!("{}", e);
        1
    }))
}
// opens a link this program made itself (always http://localhost:...)
// every word and how to write it, for the playground's help and colours
fn words_json() -> String {
    let mut all: Vec<(String, String)> = BUILTINS.iter().chain(SOFT).chain(game_list()).chain(work::list()).map(|b| (b.0.to_string(), b.2.to_string())).collect();
    all.extend(PAGE_BLOCKS.iter().chain(PAGE_WORDS).map(|w| (w.to_string(), page_like(w).to_string())));
    all.extend(lib_words().iter().filter(|w| !w.like.is_empty()).map(|w| (w.name.clone(), w.like.clone())));
    let mut seen = HashSet::new();
    all.retain(|w| !w.1.is_empty() && !w.0.contains('.') && !w.0.ends_with('_') && seen.insert(w.0.clone()));
    all.push((String::new(), KEYWORDS.iter().copied().chain(["while", "until", "in", "to", "from", "by", "live", "saved", "add", "remove", "skip", "swap", "then", "always", "when", "test", "unless", "must", "give", "choices", "remember"]).collect::<Vec<_>>().join(" ")));
    format!("{{{}}}", all.iter().map(|(n, l)| format!("{}:{}", json_str(n), json_str(l))).collect::<Vec<_>>().join(","))
}
fn open_link(url: &str) {
    if std::env::var("LAKEREK_NO_OPEN").is_ok() {
        return;
    }
    let _ = if cfg!(windows) { Command::new("explorer").arg(url).spawn() } else if cfg!(target_os = "macos") { Command::new("open").arg(url).spawn() } else { Command::new("xdg-open").arg(url).spawn() };
}

fn main() {
    if let Some(c) = run_packed() {
        std::process::exit(c);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    dap::hello();
    match run_cmd(&args) {
        Ok(c) => std::process::exit(dap::bye(c)),
        Err(e) => {
            eprintln!("{}", e);
            std::process::exit(dap::bye(1))
        }
    }
}
