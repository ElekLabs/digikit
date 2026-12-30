//! The canvas contract on the machine page provider: the cases of sdk/tests/canvas/canvas.contract.test.txt (calls, exact pixels), through the page `Canvas` over a fake of the firmware's drawing
//! calls that keeps the pixels. The tool-screen provider runs the same file (runtime/platform/ui/host/tests/canvas_conformance.rs).
use super::{Canvas, HEIGHT};
use crate::native_page::{invert_pixels, CCanvas, Surface, FONT_LARGE};
use dkrt_svc_bitmap::glyph::{Blit, Shape, Stock as GlyphStock, KIND_STATIC};
use std::ffi::{c_int, CString};
use std::format;
use std::string::String;
use std::vec::Vec;

#[path = "../../../../../sdk/tests/canvas/cases.rs"]
mod cases;
use cases::{cases, hex, int, Case, WIDTH};

#[path = "../../../../../sdk/tests/canvas/pixels.rs"]
mod pixels;
use pixels::Pixels;

fn font(s: &str) -> u32 {
    if s == "large" {
        FONT_LARGE
    } else {
        0
    }
}

use dkrt_test_support::canvas_driver::*;

/// What a case's op does on a canvas: the page canvas called directly, or the driver's canvas (the page canvas behind its `dk_canvas`, and the boxes made from it).
trait Target {
    fn op(&mut self, op: &[&str]) -> Result<(), String>;
}
struct Direct<'c, 'a, 'm>(
    &'c mut Canvas<'a, Pixels>,
    core::marker::PhantomData<&'m ()>,
);
impl Target for Direct<'_, '_, '_> {
    fn op(&mut self, op: &[&str]) -> Result<(), String> {
        let c = &mut *self.0;
        match op[0] {
            "fill" => c.fill_rect(int(op[1]), int(op[2]), int(op[3]), int(op[4]), int(op[5])),
            "invert" => c.invert_rect(int(op[1]), int(op[2]), int(op[3]), int(op[4])),
            "frame" => c.frame_rect(int(op[1]), int(op[2]), int(op[3]), int(op[4]), int(op[5])),
            "text" => c.text(int(op[1]), int(op[2]), op[3].as_bytes()),
            "text_in" => c.text_in(int(op[1]), int(op[2]), font(op[3]), op[4].as_bytes()),
            "width" => {
                let w = c.text_width_in(font(op[1]), op[2].as_bytes());
                if w != int(op[3]) {
                    return Err(format!("width {} {}: {w}, want {}", op[1], op[2], op[3]));
                }
            }
            "height" => {
                let h = c.text_height_in(font(op[1]));
                if h != int(op[2]) {
                    return Err(format!("height {}: {h}, want {}", op[1], op[2]));
                }
            }
            "blit" => {
                let cols = hex(&op[5..]);
                c.blit(&cols, int(op[2]) as u32, int(op[3]), int(op[4]));
            }
            "glyph" => {
                let (w, h, frames) = (int(op[1]) as u8, int(op[2]) as u8, int(op[3]) as u16);
                let cols = hex(&op[7..]);
                let g = Shape::new(w, h, KIND_STATIC, &cols, frames, &[], 0).unwrap();
                c.glyph(&g, int(op[4]) as usize, int(op[5]), int(op[6]));
            }
            other => panic!("unknown op {other}"),
        }
        Ok(())
    }
}
struct ViaC;
impl Target for ViaC {
    fn op(&mut self, op: &[&str]) -> Result<(), String> {
        let cstr = |s: &str| CString::new(s).unwrap();
        unsafe {
            match op[0] {
                "sub" => sd_sub(int(op[1]), int(op[2]), int(op[3]), int(op[4])),
                "endsub" => sd_end_sub(),
                "fill" => sd_fill(int(op[1]), int(op[2]), int(op[3]), int(op[4]), int(op[5])),
                "invert" => sd_invert(int(op[1]), int(op[2]), int(op[3]), int(op[4])),
                "frame" => sd_frame(int(op[1]), int(op[2]), int(op[3]), int(op[4]), int(op[5])),
                "text" => sd_text(int(op[1]), int(op[2]), cstr(op[3]).as_ptr()),
                "text_in" => sd_text_in(
                    int(op[1]),
                    int(op[2]),
                    font(op[3]) as c_int,
                    cstr(op[4]).as_ptr(),
                ),
                "width" => {
                    let w = sd_text_width_in(font(op[1]) as c_int, cstr(op[2]).as_ptr());
                    if w != int(op[3]) {
                        return Err(format!("width {} {}: {w}, want {}", op[1], op[2], op[3]));
                    }
                }
                "height" => {
                    let h = sd_text_height_in(font(op[1]) as c_int);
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
                // inside a box (the box draws it with the canvas's `blit`; the canvas's own `glyph` reads a module's image, which the host has none of)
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
                other => panic!("op {other} is not run through the C driver"),
            }
        }
        Ok(())
    }
}

/// The cases with a box run through the C driver (`dk_canvas_sub` over the page canvas's `dk_canvas`); the others call the page canvas directly (its `glyph` reads a module's
/// image, which only the ColdFire has).
fn run(case: &Case) -> Result<Vec<String>, String> {
    let mut px = Pixels::new();
    {
        let mut c = Canvas::new(&mut px, WIDTH as u32, None);
        if case.ops.iter().any(|op| op[0] == "sub") {
            let root = CCanvas::new(&mut c);
            unsafe { sd_begin(root.as_ptr()) };
            for op in &case.ops {
                ViaC.op(op)?;
            }
        } else {
            let mut direct = Direct(&mut c, core::marker::PhantomData);
            for op in &case.ops {
                direct.op(op)?;
            }
        }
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
