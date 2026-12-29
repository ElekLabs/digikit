use super::*;

#[test]
fn a_rate_outside_the_limits_has_no_period() {
    assert_eq!(Period::of(RATE_MIN - 1), None);
    assert_eq!(Period::of(RATE_MAX + 1), None);
}

#[test]
fn the_mean_period_is_that_of_the_rate_and_the_variation_stays_under_an_eighth() {
    for rate in [RATE_MIN, 500, 1000, RATE_MAX] {
        let p = Period::of(rate).unwrap();
        let counts = COUNTS_PER_SECOND / u32::from(rate);
        let low = u32::from(p.modulus(0)) + 1;
        let high = u32::from(p.modulus(u32::MAX)) + 1;
        let mean = (low + high) / 2;
        assert!(mean.abs_diff(counts) <= 1, "{rate}: {mean} != {counts}");
        assert!(high - low <= counts / 8, "{rate}");
        assert!(high - low >= counts / 17, "{rate}");
    }
}

#[test]
fn the_generator_leaves_zero() {
    assert_ne!(next_random(0), 0);
}
