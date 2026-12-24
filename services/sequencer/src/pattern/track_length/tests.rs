use super::{TrackLength, MAX_STEPS};
use crate::pattern::fields::fake::FakePattern;
use dkrt_sdk::{E_BUSY, E_NOT_FOUND, E_RANGE};

type Length = TrackLength<FakePattern>;

#[test]
fn mode_0_is_the_pattern_length_for_every_track() {
    FakePattern::set(0, 12);
    FakePattern::set_track(3, 40, 0);
    assert_eq!(Length::of(0), Ok(12));
    assert_eq!(Length::of(3), Ok(12));
}

#[test]
fn a_non_zero_mode_is_the_track_own_length() {
    FakePattern::set(1, 12);
    FakePattern::set_track(0, 16, 0);
    FakePattern::set_track(3, 40, 0);
    assert_eq!(Length::of(0), Ok(16));
    assert_eq!(Length::of(3), Ok(40));
}

#[test]
fn a_step_list_overrides_both_modes_for_its_track_only() {
    for mode in [0, 2] {
        FakePattern::set(mode, 16);
        FakePattern::set_track(1, 64, 5);
        FakePattern::set_track(2, 64, 0);
        assert_eq!(Length::of(1), Ok(5));
        assert_eq!(Length::of(2), Ok(if mode == 0 { 16 } else { 64 }));
    }
}

#[test]
fn a_step_list_count_of_128_is_a_pass_of_128_and_above_it_is_a_range_error() {
    FakePattern::set(0, 16);
    FakePattern::set_track(0, 16, 128);
    FakePattern::set_track(1, 16, 129);
    FakePattern::set_track(2, 16, 255);
    assert_eq!(Length::of(0), Ok(128));
    assert_eq!(Length::of(1), Err(E_RANGE));
    assert_eq!(Length::of(2), Err(E_RANGE));
}

#[test]
fn a_track_outside_the_firmware_table_is_a_range_error() {
    FakePattern::set(1, 16);
    assert_eq!(Length::of(16), Err(E_RANGE));
}

#[test]
fn no_live_pattern_is_busy_and_a_port_without_the_fields_is_not_found() {
    FakePattern::set(0, 16);
    FakePattern::clear();
    assert_eq!(Length::of(0), Err(E_BUSY));
    FakePattern::absent();
    assert_eq!(Length::of(0), Err(E_NOT_FOUND));
}

#[test]
fn a_length_above_the_step_table_is_a_range_error_and_128_is_the_longest() {
    FakePattern::set(0, MAX_STEPS as i16 + 1);
    assert_eq!(Length::of(0), Err(E_RANGE));
    FakePattern::set(0, MAX_STEPS as i16);
    assert_eq!(Length::of(0), Ok(MAX_STEPS));
}

#[test]
fn a_length_word_of_zero_or_with_the_sign_bit_set_wraps_at_every_tick_as_a_pass_of_one() {
    for word in [0u16, 0x8000, 0x8010, 0xffff] {
        FakePattern::set(0, word as i16);
        assert_eq!(Length::of(0), Ok(1), "pattern word {word:#x}");
        FakePattern::set(1, 16);
        FakePattern::set_track(0, word as i16, 0);
        assert_eq!(Length::of(0), Ok(1), "track word {word:#x}");
    }
}

#[test]
fn the_list_count_is_the_list_only_and_none_for_a_track_without_one() {
    FakePattern::set(1, 64);
    FakePattern::set_track(0, 64, 32);
    FakePattern::set_track(1, 64, 0);
    FakePattern::set_track(2, 64, 200);
    assert_eq!(TrackLength::<FakePattern>::list(0), Ok(Some(32)));
    assert_eq!(TrackLength::<FakePattern>::list(1), Ok(None));
    assert_eq!(
        TrackLength::<FakePattern>::list(2),
        Ok(None),
        "above the step table"
    );
    FakePattern::clear();
    assert_eq!(TrackLength::<FakePattern>::list(0), Err(E_BUSY));
    FakePattern::absent();
    assert_eq!(TrackLength::<FakePattern>::list(0), Err(E_NOT_FOUND));
}
