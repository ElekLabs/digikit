use super::*;

const COLS: [u32; 12] = [1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6]; // six frames of two columns

#[test]
fn a_static_glyph_always_draws_its_first_frame() {
    let g = Shape::new(2, 8, KIND_STATIC, &COLS[..2], 1, &[], 0).unwrap();
    assert_eq!(g.frame(0, 0, 127 * 256), 0);
    assert_eq!(g.frame(127 * 256, 0, 127 * 256), 0);
}

#[test]
fn a_value_glyph_picks_the_nearest_sample_of_the_range_through_the_map() {
    // five samples over the range, three frames: the map repeats a frame for neighbouring samples
    let map = [0u16, 0, 1, 2, 2];
    let g = Shape::new(2, 8, KIND_VALUE, &COLS[..6], 3, &map, 0).unwrap();
    let max = 127 * 256;
    assert_eq!(g.frame(0, 0, max), 0);
    assert_eq!(g.frame(max / 4, 0, max), 0); // sample 1
    assert_eq!(g.frame(max / 2, 0, max), 1); // sample 2
    assert_eq!(g.frame(max * 3 / 4, 0, max), 2); // sample 3
    assert_eq!(g.frame(max, 0, max), 2);
    // between two samples the nearer one wins
    assert_eq!(g.frame(max * 3 / 8 - 1, 0, max), 0);
    assert_eq!(g.frame(max * 3 / 8 + 1, 0, max), 1);
}

#[test]
fn a_value_outside_the_range_clamps_to_its_ends() {
    let map = [0u16, 1, 2];
    let g = Shape::new(2, 8, KIND_VALUE, &COLS[..6], 3, &map, 0).unwrap();
    assert_eq!(g.frame(-5000, 0, 1000), 0);
    assert_eq!(g.frame(9000, 0, 1000), 2);
}

#[test]
fn a_bipolar_range_picks_by_its_position_in_the_range() {
    // -64..63 in knob units: the middle of the range is the middle sample
    let map = [0u16, 1, 2];
    let g = Shape::new(2, 8, KIND_VALUE, &COLS[..6], 3, &map, 0).unwrap();
    let (min, max) = (-64 * 256, 63 * 256);
    assert_eq!(g.frame(min, min, max), 0);
    assert_eq!(g.frame((min + max) / 2, min, max), 1);
    assert_eq!(g.frame(max, min, max), 2);
}

#[test]
fn a_value_glyph_without_a_map_spreads_its_frames_over_the_range() {
    let g = Shape::new(2, 8, KIND_VALUE, &COLS, 6, &[], 0).unwrap();
    assert_eq!(g.frame(0, 0, 500), 0);
    assert_eq!(g.frame(500, 0, 500), 5);
    assert_eq!(g.frame(250, 0, 500), 3);
}

#[test]
fn a_states_glyph_shows_the_state_of_the_knob_unit() {
    let g = Shape::new(2, 8, KIND_STATES, &COLS, 6, &[], 4).unwrap();
    // range 1..=4: the minimum is state 0
    let (min, max) = (256, 4 * 256);
    assert_eq!(g.frame(256, min, max), 0);
    assert_eq!(g.frame(3 * 256, min, max), 2);
    assert_eq!(g.frame(4 * 256, min, max), 3);
    // a value past the last state keeps the last
    assert_eq!(g.frame(9 * 256, min, max), 3);
    assert_eq!(g.frame(0, min, max), 0);
}

#[test]
fn a_glyph_the_blit_cannot_take_is_refused() {
    assert!(Shape::new(2, 33, KIND_STATIC, &COLS, 1, &[], 0).is_none()); // more than 32 rows
    assert!(Shape::new(0, 8, KIND_STATIC, &COLS, 1, &[], 0).is_none());
    assert!(Shape::new(2, 8, KIND_STATIC, &COLS[..1], 1, &[], 0).is_none()); // fewer columns than a frame
    assert!(Shape::new(2, 8, KIND_STATIC, &COLS, 0, &[], 0).is_none());
}

#[test]
fn the_columns_of_a_frame_are_its_slice_and_a_frame_past_the_end_is_the_last() {
    let g = Shape::new(2, 8, KIND_VALUE, &COLS, 6, &[], 0).unwrap();
    assert_eq!(g.columns(2), &[3, 3]);
    assert_eq!(g.columns(99), &[6, 6]);
}

/// The frame choice against the golden table the C helper `dk_glyph_frame_at` is checked against (sdk/tests/glyph/frame_at.c): one rule, two implementations.
#[test]
fn the_frame_a_value_picks_follows_the_golden_table() {
    let golden = include_str!("../../../../../sdk/tests/glyph/frame-at.golden");
    let mut rows = 0;
    for line in golden
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let n: std::vec::Vec<i64> = line.split(' ').map(|w| w.parse().unwrap()).collect();
        let (kind, fc, sc) = (n[0] as u8, n[1] as u16, n[2] as u16);
        let map: std::vec::Vec<u16> = n[7..].iter().map(|&m| m as u16).collect();
        let frames = std::vec![0u32; fc as usize];
        let g = Shape::new(1, 1, kind, &frames, fc, &map, sc).unwrap();
        assert_eq!(
            g.frame(n[5] as i32, n[3] as i32, n[4] as i32) as i64,
            n[6],
            "{line}"
        );
        rows += 1;
    }
    assert!(rows > 100);
}

#[test]
fn address_zero_is_no_glyph() {
    assert!(!Shape::is_address(0));
    assert!(Shape::is_address(0x4000_0000));
    // the builder calls and the canvas pass a module's NULL through `read`: it must answer `None` before it reads
    assert!(unsafe { Shape::read(0) }.is_none());
}
