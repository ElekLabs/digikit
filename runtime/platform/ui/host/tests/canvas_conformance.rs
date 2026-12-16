//! The canvas contract on the tool-screen provider: the cases of sdk/tests/canvas/canvas.contract.test.txt (calls, exact pixels), through the C canvas of core/ui over a fake of the firmware's
//! drawing calls (tests/c/canvas_pixels.c). The machine page provider runs the same file (services/machines/src/native_page/canvas/conformance.rs).
use dkui_host::session;
use std::ffi::{c_int, CString};

extern "C" {
    fn cp_begin();
    fn cp_pixel(x: c_int, y: c_int) -> c_int;
    fn sd_fill(x0: c_int, y0: c_int, x1: c_int, y1: c_int, c: c_int);
    fn sd_invert(x0: c_int, y0: c_int, x1: c_int, y1: c_int);
    fn sd_frame(x0: c_int, y0: c_int, x1: c_int, y1: c_int, c: c_int);
    fn sd_text(x: c_int, y: c_int, s: *const std::ffi::c_char);
    fn sd_text_in(x: c_int, y: c_int, font: c_int, s: *const std::ffi::c_char);
    fn sd_text_width_in(font: c_int, s: *const std::ffi::c_char) -> c_int;
    fn sd_text_height_in(font: c_int) -> c_int;
    fn sd_sub(x: c_int, y: c_int, w: c_int, h: c_int);
    fn sd_end_sub();
    fn sd_blit(columns: *const u32, w: u32, h: u32, x: c_int, y: c_int);
    fn sd_glyph(w: u32, h: u32, frames: u32, frame: u32, x: c_int, y: c_int, columns: *const u32);
}

#[path = "../../../../../sdk/tests/canvas/cases.rs"]
mod cases;
use cases::{cases, hex, int, Case, WIDTH};
const HEIGHT: usize = 53;

fn font(s: &str) -> c_int {
    (s == "large") as c_int
}

/// The pixels of the canvas as the case writes them, or the first failed measure. The fake's state is the case's alone: it is begun before, whatever the case answers; the ops are the driver's (sdk/tests/canvas/sub_driver.c), which runs a box through `dk_canvas_sub`.
fn run(case: &Case) -> Result<Vec<String>, String> {
    unsafe { cp_begin() };
    draw_and_read(case)
}

fn draw_and_read(case: &Case) -> Result<Vec<String>, String> {
    for op in &case.ops {
        let cstr = |s: &str| CString::new(s).unwrap();
        unsafe {
            match op[0] {
                "fill" => sd_fill(int(op[1]), int(op[2]), int(op[3]), int(op[4]), int(op[5])),
                "invert" => sd_invert(int(op[1]), int(op[2]), int(op[3]), int(op[4])),
                "frame" => sd_frame(int(op[1]), int(op[2]), int(op[3]), int(op[4]), int(op[5])),
                "sub" => sd_sub(int(op[1]), int(op[2]), int(op[3]), int(op[4])),
                "endsub" => sd_end_sub(),
                "text" => sd_text(int(op[1]), int(op[2]), cstr(op[3]).as_ptr()),
                "text_in" => sd_text_in(int(op[1]), int(op[2]), font(op[3]), cstr(op[4]).as_ptr()),
                "width" => {
                    let w = sd_text_width_in(font(op[1]), cstr(op[2]).as_ptr());
                    if w != int(op[3]) {
                        return Err(format!("width {} {}: {w}, want {}", op[1], op[2], op[3]));
                    }
                }
                "height" => {
                    let h = sd_text_height_in(font(op[1]));
                    if h != int(op[2]) {
                        return Err(format!("height {}: {h}, want {}", op[1], op[2]));
                    }
                }
                "blit" => {
                    let cols = hex(&op[5..]);
                    sd_blit(
                        cols.as_ptr(),
                        int(op[1]) as u32,
                        int(op[2]) as u32,
                        int(op[3]),
                        int(op[4]),
                    );
                }
                "glyph" => {
                    let cols = hex(&op[7..]);
                    sd_glyph(
                        int(op[1]) as u32,
                        int(op[2]) as u32,
                        int(op[3]) as u32,
                        int(op[4]) as u32,
                        int(op[5]),
                        int(op[6]),
                        cols.as_ptr(),
                    );
                }
                other => panic!("unknown op {other}"),
            }
        }
    }
    let [cx, cy, cw, ch] = case.crop;
    let mut rows = Vec::new();
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let inside = (cx..cx + cw).contains(&x) && (cy..cy + ch).contains(&y);
            if !inside && unsafe { cp_pixel(x as c_int, y as c_int) } != 0 {
                return Err(format!("pixel ({x}, {y}) is lit outside the crop"));
            }
        }
    }
    for y in cy..cy + ch {
        rows.push(
            (cx..cx + cw)
                .map(|x| {
                    if unsafe { cp_pixel(x as c_int, y as c_int) } != 0 {
                        '#'
                    } else {
                        '.'
                    }
                })
                .collect(),
        );
    }
    Ok(rows)
}

#[test]
fn every_case_of_the_canvas_contract_draws_its_pixels() {
    let _g = session();
    let cases = cases();
    assert!(cases.len() > 20, "the cases file was read");
    let mut failed = Vec::new();
    for case in &cases {
        match run(case) {
            Ok(rows) if rows == case.rows => {}
            Ok(rows) => failed.push(format!(
                "{}:\n{}\nwant:\n{}",
                case.name,
                rows.join("\n"),
                case.rows.join("\n")
            )),
            Err(e) => failed.push(format!("{}: {e}", case.name)),
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n\n"));
}
