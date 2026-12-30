//! The reader of `canvas.contract.test.txt`, the canvas contract: compiled by path into each provider's conformance test (`runtime/platform/ui/host/tests/canvas_conformance.rs`,
//! `services/machines/src/native_page/canvas/conformance.rs` and `packages/dkstories/src/canvas_c/conformance.rs`), so the file has one parser. Test code only; the provider side (what an op draws) stays in each test.
use std::vec::Vec;

const CASES: &str = include_str!("canvas.contract.test.txt");

/// The pixel width of the canvas of every case.
pub const WIDTH: usize = 99;

/// One case: its name, the crop box `[x, y, w, h]` that may be lit, the op lines (an op name and its words) and the expected rows of `#` and `.`.
pub struct Case<'a> {
    pub name: &'a str,
    pub crop: [usize; 4],
    pub ops: Vec<Vec<&'a str>>,
    pub rows: Vec<&'a str>,
}

/// Every case of the file.
pub fn cases() -> Vec<Case<'static>> {
    let mut out = Vec::new();
    let mut lines = CASES
        .lines()
        .filter(|l| !l.starts_with("# ") && *l != "#" && !l.trim().is_empty());
    while let Some(head) = lines.next() {
        let name = head.strip_prefix("case ").expect("a `case NAME` line");
        let mut case = Case {
            name,
            crop: [0; 4],
            ops: Vec::new(),
            rows: Vec::new(),
        };
        let mut in_pixels = false;
        for line in lines.by_ref() {
            if line == "end" {
                break;
            }
            if in_pixels {
                case.rows.push(line);
            } else if line == "pixels" {
                in_pixels = true;
            } else if let Some(c) = line.strip_prefix("crop ") {
                let v: Vec<usize> = c.split(' ').map(|n| n.parse().unwrap()).collect();
                case.crop = [v[0], v[1], v[2], v[3]];
            } else {
                let op: Vec<&str> = line
                    .strip_prefix("op ")
                    .expect("an op line")
                    .split(' ')
                    .collect();
                case.ops.push(op);
            }
        }
        out.push(case);
    }
    out
}

/// A decimal word of an op.
pub fn int(s: &str) -> i32 {
    s.parse().unwrap()
}

/// The hexadecimal column words of a `blit` or `glyph` op.
pub fn hex(words: &[&str]) -> Vec<u32> {
    words
        .iter()
        .map(|w| u32::from_str_radix(w, 16).unwrap())
        .collect()
}
