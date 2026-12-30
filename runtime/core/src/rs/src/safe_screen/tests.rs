use super::*;

fn lit(buf: &[u8; FRAME_BYTES], x: usize, y: usize) -> bool {
    buf[8 * x + (63 - y) / 8] >> (7 - (63 - y) % 8) & 1 != 0
}

fn frame(reason: u32) -> [u8; FRAME_BYTES] {
    let mut b = [0; FRAME_BYTES];
    render(reason, &mut b);
    b
}

#[test]
fn width_is_six_columns_a_character_less_one_gap() {
    assert_eq!(text_width("", 1), 0);
    assert_eq!(text_width("A", 1), 5);
    assert_eq!(text_width("SAFE MODE", 2), 106);
    assert_eq!(text_width("SELECTION UNREADABLE", 1), 119);
    assert_eq!(text_width("NO MODULES LOADED", 1), 101);
}

#[test]
fn every_reason_fits_on_the_screen() {
    for r in [SAFE_KEY, SAFE_COUNTER, SAFE_FLAG, SAFE_DSP, SAFE_PANIC, SAFE_READ] {
        assert!(!reason_text(r).is_empty());
        assert!(text_width(reason_text(r), 1) <= WIDTH);
    }
    assert_eq!(reason_text(SAFE_NONE), "");
}

#[test]
fn known_pixels_of_the_title() {
    let b = frame(SAFE_KEY);
    // "SAFE MODE" at 2x: x0 = (128 - 106) / 2 = 11, y0 = 10. 'S' column 0 is 0x46: rows 1, 2 and 6 are lit.
    assert!(!lit(&b, 11, 10) && !lit(&b, 12, 11)); // row 0 of the glyph is dark
    assert!(lit(&b, 11, 12) && lit(&b, 12, 13) && lit(&b, 11, 13)); // row 1 at 2x covers y 12 and 13
    assert!(lit(&b, 11, 14) && lit(&b, 11, 22));
    assert!(!lit(&b, 11, 16)); // row 3 of column 0 is dark
    // the blank column after the glyph (x = 11 + 10 and 11)
    assert!(!lit(&b, 21, 14) && !lit(&b, 22, 14));
    // nothing outside the text rows: the top rows and the bottom rows are black
    for x in 0..WIDTH {
        assert!(!lit(&b, x, 0) && !lit(&b, x, 63));
    }
}

#[test]
fn bit_layout_is_the_panels_vertical_order() {
    // measured on hardware: y = 0 is the top row, stored in the last byte of the column, bit 0
    let b = frame(SAFE_KEY);
    // first glyph column of the title, pixel (11, 12): byte 94, mask 0x10; pixel (11, 10) in the same byte is dark
    assert_ne!(b[94] & 0x10, 0);
    assert_eq!(b[94] & 0x04, 0);
    // the top-left corner (0, 0) is byte 7 mask 0x01 and the bottom-left (0, 63) is byte 0 mask 0x80: both dark
    assert_eq!(b[7] & 0x01, 0);
    assert_eq!(b[0] & 0x80, 0);
    // the lit title lies in the top-left area: some byte of columns 11..22, upper half of the screen
    assert!(b[8 * 11 + 4..8 * 11 + 8].iter().any(|&v| v != 0));
    assert!(b[8 * 11..8 * 11 + 4].iter().all(|&v| v == 0));
}

#[test]
fn the_reason_changes_only_line_two() {
    let key = frame(SAFE_KEY);
    let counter = frame(SAFE_COUNTER);
    assert_ne!(key, counter);
    for x in 0..WIDTH {
        for y in (0..32).chain(40..64) {
            assert_eq!(lit(&key, x, y), lit(&counter, x, y), "({x},{y})");
        }
    }
    assert_ne!(frame(SAFE_PANIC), frame(SAFE_READ));
}

#[test]
fn the_core_only_screen_names_its_reason_on_the_second_line() {
    let all = [
        CoreOnlyReason::PackageMissing,
        CoreOnlyReason::PackageIncompatible,
        CoreOnlyReason::PackageDamaged,
        CoreOnlyReason::PackageUnreadable,
        CoreOnlyReason::MemoryUnavailable,
        CoreOnlyReason::Crashes,
    ];
    let mut frames = Vec::new();
    for r in all {
        assert!(!core_only_text(r).is_empty());
        assert!(text_width(core_only_text(r), 1) <= WIDTH, "{r:?}");
        let mut b = [0; FRAME_BYTES];
        render_core_only(r, &mut b);
        assert!(!frames.contains(&b), "{r:?}: each reason has its own frame");
        frames.push(b);
    }
    // the title differs from the safe screen's, and only the second line differs between two reasons
    assert_ne!(frames[0], frame(SAFE_KEY));
    for x in 0..WIDTH {
        for y in (0..32).chain(40..64) {
            assert_eq!(lit(&frames[0], x, y), lit(&frames[5], x, y), "({x},{y})");
        }
    }
}

/// The device tests compare the intro framebuffer with these files (`tests/fixtures/{safe,core}-*.bin`). `DK_BLESS=1` rewrites them.
#[test]
fn fixtures_match_the_renderer() {
    let core = |reason| {
        let mut b = [0; FRAME_BYTES];
        render_core_only(reason, &mut b);
        b
    };
    let cases = [
        ("safe-key.bin", frame(SAFE_KEY)),
        ("safe-counter.bin", frame(SAFE_COUNTER)),
        ("core-crashes.bin", core(CoreOnlyReason::Crashes)),
        ("core-missing.bin", core(CoreOnlyReason::PackageMissing)),
    ];
    for (name, want) in cases {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/").to_string() + name;
        if std::env::var("DK_BLESS").is_ok() {
            std::fs::write(&path, want).unwrap();
        }
        let got = std::fs::read(&path).unwrap_or_else(|_| panic!("{path} missing: run with DK_BLESS=1"));
        assert!(got == want, "{name} differs from the renderer: run with DK_BLESS=1");
    }
}
