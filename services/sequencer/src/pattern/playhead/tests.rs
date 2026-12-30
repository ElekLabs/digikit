use super::Playhead;
use crate::firmware::current_steps::fake::FakeSteps;
use crate::firmware::transport::fake::FakeTransport;
use crate::pattern::fields::fake::FakePattern;
use dkrt_sdk::proto::E_STATE;
use dkrt_sdk::{E_BUSY, E_NOT_FOUND};

type Head = Playhead<FakePattern, FakeSteps, FakeTransport>;

#[test]
fn a_playing_track_is_at_its_counter() {
    FakeTransport::set(false);
    FakePattern::set(0, 16);
    FakeSteps::set(2, 9);
    assert_eq!(Head::of(2), Ok(9));
}

#[test]
fn a_stopped_transport_has_no_position_whatever_the_counter_holds() {
    FakeTransport::set(true);
    FakePattern::set(0, 16);
    FakeSteps::set(2, 9);
    assert_eq!(Head::of(2), Err(E_STATE));
}

#[test]
fn a_step_list_reduces_the_counter_to_the_position_in_the_list() {
    FakeTransport::set(false);
    FakePattern::set(0, 16);
    FakePattern::set_track(1, 64, 5);
    FakeSteps::set(1, 13);
    assert_eq!(Head::of(1), Ok(3));
}

#[test]
fn a_counter_past_a_shorter_length_wraps() {
    FakeTransport::set(false);
    FakePattern::set(0, 12);
    FakeSteps::set(0, 14);
    assert_eq!(Head::of(0), Ok(2));
}

#[test]
fn no_live_pattern_is_busy() {
    FakeTransport::set(false);
    FakePattern::clear();
    assert_eq!(Head::of(0), Err(E_BUSY));
}

#[test]
fn a_port_without_the_counter_is_not_found_never_step_0() {
    FakeTransport::set(false);
    FakePattern::set(0, 16);
    FakeSteps::set(2, 9);
    FakeSteps::absent(true);
    assert_eq!(Head::of(2), Err(E_NOT_FOUND));
    FakeSteps::absent(false);
    assert_eq!(Head::of(2), Ok(9));
}
