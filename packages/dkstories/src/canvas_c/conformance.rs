//! The canvas contract on the stories host's `dk_canvas`: the cases of sdk/tests/canvas/canvas.contract.test.txt (calls, exact pixels), through the C table of `canvas_c.rs` over the
//! machines page `Canvas` on a fake of the firmware's drawing calls that keeps the pixels. The machine page and the tool-screen providers run the same file
//! (services/machines/src/native_page/canvas/conformance.rs, runtime/platform/ui/host/tests/canvas_conformance.rs). Every case runs through the C driver, which draws with the table.
use super::run as run_story;
use dkrt_svc_bitmap::glyph::{Blit, Stock as GlyphStock};
use dkrt_svc_machines::native_page::{invert_pixels, Canvas, Surface, FONT_LARGE};
use dkrt_test_support::canvas_driver::*;
use std::ffi::{c_int, CString};

#[path = "../../../../sdk/tests/canvas/cases.rs"]
mod cases;
use cases::{cases, hex, int, Case, WIDTH};

/// The height of the canvas of every case.
const HEIGHT: i32 = 53;

#[path = "../../../../sdk/tests/canvas/pixels.rs"]
mod pixels;
use pixels::Pixels;

fn font(s: &str) -> c_int {
    (s == "large") as c_int
}

/// One op through the C driver, on the current box of the table.
fn op(op: &[&str]) -> Result<(), String> {
    let cstr = |s: &str| CString::new(s).unwrap();
    unsafe {
        match op[0] {
            "sub" => sd_sub(int(op[1]), int(op[2]), int(op[3]), int(op[4])),
            "endsub" => sd_end_sub(),
            "fill" => sd_fill(int(op[1]), int(op[2]), int(op[3]), int(op[4]), int(op[5])),
            "invert" => sd_invert(int(op[1]), int(op[2]), int(op[3]), int(op[4])),
            "frame" => sd_frame(int(op[1]), int(op[2]), int(op[3]), int(op[4]), int(op[5])),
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
    Ok(())
}

fn run(case: &Case) -> Result<Vec<String>, String> {
    let mut px = Pixels::new();
    {
        let mut c = Canvas::screen(&mut px, WIDTH as u32, HEIGHT as u32);
        let mut failed = Ok(());
        run_story(&mut c, |root, _| {
            unsafe { sd_begin(root.cast()) };
            failed = case.ops.iter().try_for_each(|o| op(o));
        });
        failed?;
    }
    let [cx, cy, cw, ch] = case.crop;
    for y in 0..HEIGHT as usize {
        for x in 0..WIDTH {
            let inside = (cx..cx + cw).contains(&x) && (cy..cy + ch).contains(&y);
            if !inside && px.lit[x][y] {
                return Err(format!("pixel ({x}, {y}) is lit outside the crop"));
            }
        }
    }
    Ok((cy..cy + ch)
        .map(|y| {
            (cx..cx + cw)
                .map(|x| if px.lit[x][y] { '#' } else { '.' })
                .collect()
        })
        .collect())
}

#[test]
fn every_case_of_the_canvas_contract_draws_its_pixels() {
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
