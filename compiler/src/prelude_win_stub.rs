// ---- game window on Mac + Linux: not there yet, so say what to do instead ----
fn no_window(line: usize) -> ! {
    die(line, "The game window only works in Windows exes for now.".to_string(), "make a browser page instead, it works everywhere:  lakerek web file.lak")
}
fn w_window(_w: f64, _h: f64, _t: String, line: usize) { no_window(line) }
fn w_color(_c: String, line: usize) { no_window(line) }
fn w_circle(_x: f64, _y: f64, _r: f64, line: usize) { no_window(line) }
fn w_box(_x: f64, _y: f64, _w: f64, _h: f64, line: usize) { no_window(line) }
fn w_triangle(_a: f64, _b: f64, _c: f64, _d: f64, _e: f64, _f: f64, line: usize) { no_window(line) }
fn w_follow(_x: f64, _y: f64, line: usize) { no_window(line) }
fn w_follow_off() {}
fn w_sparks(_x: f64, _y: f64, line: usize) { no_window(line) }
fn w_line(_a: f64, _b: f64, _c: f64, _d: f64, line: usize) { no_window(line) }
fn w_write(_x: f64, _y: f64, _s: String, line: usize) { no_window(line) }
fn w_clear() { term_clear() }
fn w_show(line: usize) { no_window(line) }
fn w_frame(line: usize) { no_window(line) }
fn w_finish() {}
fn w_key(_k: String, line: usize) -> bool { no_window(line) }
fn w_mousex(line: usize) -> f64 { no_window(line) }
fn w_mousey(line: usize) -> f64 { no_window(line) }
fn w_click(line: usize) -> bool { no_window(line) }
fn w_rclick(line: usize) -> bool { no_window(line) }
fn w_camera(_x: f64, _y: f64, _z: f64, _t: f64, _l: f64, line: usize) { no_window(line) }
fn w_cube(_x: f64, _y: f64, _z: f64, line: usize) { no_window(line) }
fn w_ball(_x: f64, _y: f64, _z: f64, _s: f64, line: usize) { no_window(line) }
fn w_block(_x: f64, _y: f64, _z: f64, _w: f64, _h: f64, _d: f64, line: usize) { no_window(line) }
fn w_cone(_x: f64, _y: f64, _z: f64, _s: f64, _h: f64, line: usize) { no_window(line) }
fn w_tube(_x: f64, _y: f64, _z: f64, _s: f64, _h: f64, line: usize) { no_window(line) }
fn w_spin(_a: f64, _b: f64, line: usize) { no_window(line) }
fn w_light(_x: f64, _y: f64, _z: f64, line: usize) { no_window(line) }
fn w_fog(_a: f64, _b: f64, line: usize) { no_window(line) }
