use super::*;

/// The 32 samples `s[i] = 1000 * i`, so that every value of the interpolation is easy to compute by hand.
fn ramp() -> [i16; SAMPLES] {
    let mut s = [0i16; SAMPLES];
    for (i, v) in s.iter_mut().enumerate() {
        *v = 1000 * i as i16;
    }
    s
}

#[test]
fn the_interpolation_gives_the_sample_at_a_cell_start_and_the_mean_at_its_middle() {
    let s = ramp();
    // phase 0: sample 0, as Q31 (Q15 << 16)
    assert_eq!(interp(&s, 0), 0);
    // cell 3 starts at 3 << 27: sample 3000
    assert_eq!(interp(&s, 3 << 27), 3000 << 16);
    // the middle of cell 3: fraction 0x4000 of 0x8000 -> (3000 + 4000) / 2 = 3500
    assert_eq!(interp(&s, (3 << 27) | (1 << 26)), 3500 << 16);
    // a quarter: 3250
    assert_eq!(interp(&s, (3 << 27) | (1 << 25)), 3250 << 16);
}

#[test]
fn the_last_cell_wraps_to_the_first_sample() {
    let s = ramp();
    // cell 31 is 31000, the next is sample 0: the middle is 15500
    assert_eq!(interp(&s, (31 << 27) | (1 << 26)), 15500 << 16);
    // a full swing across one cell keeps the 32-bit result exact: -32768 to 32767
    let mut t = [0i16; SAMPLES];
    t[0] = -32768;
    t[1] = 32767;
    assert_eq!(interp(&t, 0), -32768 << 16);
    assert_eq!(interp(&t, 1 << 26), (-32768 << 16) + (65535 << 15));
}
