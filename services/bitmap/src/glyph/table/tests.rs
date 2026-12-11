use super::*;

#[test]
fn a_parameter_has_the_glyph_it_was_given_and_others_none() {
    let mut t = GlyphTable::<4>::new();
    assert!(t.is_empty());
    assert!(t.set(0x91, 0x5000, 0, 127 * 256));
    assert_eq!(
        t.find(0x91),
        Some(Entry {
            code: 0x91,
            glyph: 0x5000,
            min: 0,
            max: 127 * 256
        })
    );
    assert_eq!(t.find(0x92), None);
    assert!(!t.is_empty());
}

#[test]
fn setting_a_code_again_replaces_its_entry_and_zero_clears_it() {
    let mut t = GlyphTable::<4>::new();
    t.set(7, 0x100, 0, 10);
    t.set(7, 0x200, 0, 20);
    assert_eq!(t.find(7).unwrap().glyph, 0x200);
    t.set(7, 0, 0, 0);
    assert_eq!(t.find(7), None);
    assert!(t.is_empty());
    // clearing a code that has none does nothing
    assert!(t.set(8, 0, 0, 0));
}

#[test]
fn a_full_table_refuses_a_new_code_and_a_cleared_entry_is_reused() {
    let mut t = GlyphTable::<4>::new();
    for c in 1..=4u32 {
        assert!(t.set(c, 0x100 + c, 0, 1));
    }
    assert!(!t.set(1000, 0x999, 0, 1));
    t.set(2, 0, 0, 0);
    assert!(t.set(1000, 0x999, 0, 1));
    assert_eq!(t.find(1000).unwrap().glyph, 0x999);
}

#[test]
fn code_zero_never_has_a_glyph() {
    let mut t = GlyphTable::<4>::new();
    assert!(!t.set(0, 0x100, 0, 1));
    assert_eq!(t.find(0), None);
}
