//! The stock filter (docs/findings/201-stock-encoder-filter.md) against its own numbers: the classes of section 2, the rules of section 1.
use super::*;
use crate::TurnStep;

/// Class B (unit rows: LEV, PAN, CFADE): no lockout, 3 counts a step, velocity gain 2, coarse steps 4.
const B: TurnCurve = TurnCurve::new(
    true,
    TurnStep::new(2, 3, 1, true),
    TurnStep::new(2, 3, 4, true),
    1,
    4,
);
/// Class D (stepped rows): lockout, 6 counts a step.
const D: TurnCurve = TurnCurve::new(
    false,
    TurnStep::new(0, 6, 1, true),
    TurnStep::new(0, 6, 4, true),
    1,
    8,
);
/// Class A (fine rows, the tune): no lockout, a step a count, raw units on a normal turn.
const A: TurnCurve = TurnCurve::new(
    true,
    TurnStep::new(18, 1, 1, false),
    TurnStep::new(2, 3, 1, true),
    1,
    12,
);
/// Class X3 (the sample slot): lockout, 4 counts a step, raw units.
const X3: TurnCurve = TurnCurve::new(
    false,
    TurnStep::new(1, 4, 1, false),
    TurnStep::new(1, 4, 4, false),
    1,
    4,
);

const MIN: i32 = -(128 << 8);
const MAX: i32 = 127 << 8;

/// A knob, its curve and the value it drives.
struct Rig {
    knob: KnobMotion,
    curve: TurnCurve,
    value: i32,
    /// The block clock reading of the rig.
    now: u32,
}

impl Rig {
    fn new(curve: TurnCurve) -> Rig {
        let mut knob = KnobMotion::new();
        knob.settle_to(0); // the clock starts at the first reading
        Rig {
            knob,
            curve,
            value: 0,
            now: 0,
        }
    }

    /// An event of `counts`; the change of the value it makes.
    fn turn(&mut self, counts: i32) -> i32 {
        self.turn_by(counts, false)
    }

    fn turn_by(&mut self, counts: i32, coarse: bool) -> i32 {
        let next = self
            .knob
            .turn(0, &self.curve, counts, coarse, self.value, MIN..=MAX);
        let moved = next - self.value;
        self.value = next;
        moved
    }

    /// The events of a list, the changes they make.
    fn run<const N: usize>(&mut self, events: &[i32; N]) -> [i32; N] {
        let mut moved = [0; N];
        for (m, c) in moved.iter_mut().zip(events) {
            *m = self.turn(*c);
        }
        moved
    }

    /// `n` settle periods of 100 ms pass.
    fn ticks(&mut self, n: u32) {
        self.now += n * SETTLE_BLOCKS;
        self.knob.settle_to(self.now);
    }

    /// Drain the dead zone with one event that opens the bucket (24) and leaves the filter state clean.
    fn open(mut self, counts: i32) -> Rig {
        assert_eq!(self.turn(counts), 0);
        assert_eq!(self.knob.bucket(), BUCKET_OPEN);
        self
    }

    fn state(&self) -> (i32, i32, i32) {
        (
            self.knob.residue(),
            self.knob.velocity(),
            self.knob.bucket(),
        )
    }
}

#[test]
fn a_new_knob_starts_at_rest_in_the_stock_bucket() {
    let k = KnobMotion::new();
    assert_eq!(k.bucket(), 48);
    assert_eq!(
        (k.stamp(), k.touch(), k.velocity(), k.residue()),
        (0, 0, 0, 0)
    );
}

#[test]
fn from_rest_eight_counts_are_swallowed_before_the_first_step() {
    // 3 per swallowed count: 48 -> 24 in 8 counts, then the events emit; B needs 3 counts for a step
    let mut r = Rig::new(B);
    assert_eq!(r.run(&[1; 8]), [0; 8]);
    assert_eq!(r.state(), (0, 0, 24));
    assert_eq!(r.run(&[1, 1, 1, 1, 1, 1]), [0, 0, 256, 0, 0, 256]);
    assert_eq!(r.state(), (0, 0, 24)); // class B never charges the bucket
}

#[test]
fn a_swallowed_event_adds_nothing_to_the_residue() {
    let mut r = Rig::new(B);
    r.turn(2);
    assert_eq!(r.state(), (0, 0, 42));
}

#[test]
fn the_drain_stops_at_zero() {
    let mut r = Rig::new(B);
    r.turn(100);
    assert_eq!(r.knob.bucket(), 0);
}

#[test]
fn the_residue_carries_and_resets_on_a_reversal() {
    let mut r = Rig::new(B).open(8);
    assert_eq!(r.run(&[1, 1]), [0, 0]);
    assert_eq!(r.knob.residue(), 2);
    // a reversal drops the residue: -1 starts over at -1 and +1 at +1
    assert_eq!(r.turn(-1), 0);
    assert_eq!(r.knob.residue(), -1);
    assert_eq!(r.turn(1), 0);
    assert_eq!(r.knob.residue(), 1);
    // 3 counts after the residue 1: 4 / 3 = 1 step, and the output clears the residue
    assert_eq!(r.turn(3), 256);
    assert_eq!(r.knob.residue(), 0);
}

#[test]
fn a_negative_turn_steps_down() {
    let mut r = Rig::new(B).open(-8);
    assert_eq!(r.run(&[-1, -1, -1]), [0, 0, -256]);
}

#[test]
fn the_lockout_swallows_three_events_after_each_stepped_row_step() {
    // class D: 8 counts open the dead zone; a step of 6 counts charges 48 (to 72); 6 counts drain 18 an event: 72, 54, 36 swallowed, 18 emits
    let mut r = Rig::new(D);
    assert_eq!(r.run(&[8, 6, 6, 6, 6, 6]), [0, 256, 0, 0, 0, 256]);
    assert_eq!(r.state(), (0, 0, 66));
}

#[test]
fn the_lockout_charge_has_no_cap_and_ticks_do_not_reduce_it() {
    let mut r = Rig::new(D);
    r.run(&[8, 6]);
    assert_eq!(r.knob.bucket(), 72);
    r.ticks(30);
    assert_eq!(r.knob.bucket(), 72);
}

#[test]
fn the_tick_refills_one_up_to_48() {
    let mut r = Rig::new(B).open(8);
    assert_eq!(r.knob.bucket(), 24);
    r.ticks(5);
    assert_eq!(r.knob.bucket(), 29);
    r.ticks(100);
    assert_eq!(r.knob.bucket(), 48);
    // back at rest the dead zone is back
    assert_eq!(r.run(&[3, 3, 3]), [0, 0, 0]);
}

#[test]
fn a_part_step_event_of_a_ratchet_class_keeps_the_velocity_until_12_counts() {
    // class B: velocity gain (2 * steps) / 8: 11 counts are 3 steps and add 0, 12 counts are 4 steps and add 1
    let mut r = Rig::new(B).open(8);
    assert_eq!(r.turn(11), 3 * 256);
    assert_eq!(r.state(), (0, 0, 24));
    assert_eq!(r.turn(12), 4 * 256);
    assert_eq!(r.state(), (0, 1, 24));
}

#[test]
fn the_velocity_ratchet_multiplies_the_steps_of_the_next_turn_and_decays_by_two_thirds() {
    let mut r = Rig::new(B).open(8);
    // each 12 counts: 4 steps times max(1, velocity before), velocity + 1 after
    assert_eq!(r.run(&[12, 12, 12, 12]), [1024, 1024, 2048, 3072]);
    assert_eq!(r.knob.velocity(), 4);
    r.ticks(1);
    assert_eq!(r.knob.velocity(), 2); // 8 / 3
    r.ticks(1);
    assert_eq!(r.knob.velocity(), 1); // 4 / 3
    r.ticks(1);
    assert_eq!(r.knob.velocity(), 0); // 2 / 3
}

#[test]
fn the_velocity_decay_truncates_toward_zero() {
    let mut r = Rig::new(B);
    r.knob.velocity = -5;
    let mut seen = [0; 4];
    for v in seen.iter_mut() {
        r.ticks(1);
        *v = r.knob.velocity();
    }
    assert_eq!(seen, [-3, -2, -1, 0]);
}

#[test]
fn a_reversal_drops_the_velocity() {
    let mut r = Rig::new(B).open(8);
    r.run(&[12, 12, 12]);
    assert_eq!(r.knob.velocity(), 3);
    // -3 counts: one step down at gain 1 (velocity reset to 0 first), the velocity stays 0
    assert_eq!(r.turn(-3), -256);
    assert_eq!(r.knob.velocity(), 0);
}

#[test]
fn a_coarse_event_uses_the_coarse_part_and_multiplier_and_drops_the_velocity() {
    let mut r = Rig::new(B).open(8);
    r.run(&[12, 12]);
    assert_eq!(r.knob.velocity(), 2);
    // 1 count x4 = 4: 4 / 3 = 1 quotient, coarse step 4 = 4 steps at gain 1; the ratchet runs after the reset (2 * 4 / 8 = 1)
    assert_eq!(r.turn_by(1, true), 4 * 256);
    assert_eq!(r.knob.velocity(), 1);
}

#[test]
fn class_a_moves_raw_units_when_normal_and_whole_units_when_coarse() {
    let mut r = Rig::new(A).open(8);
    // a step a count, raw: 1 count = 1; 3 counts = 3 and the ratchet adds 18 * 3 / 8 = 6
    assert_eq!(r.turn(1), 1);
    assert_eq!(r.turn(3), 3);
    assert_eq!(r.knob.velocity(), 6);
    // gain 6 on one count: 6 raw units, and the velocity climbs by 18 / 8 = 2
    assert_eq!(r.turn(1), 6);
    assert_eq!(r.knob.velocity(), 8);
    // coarse: x12 of 1 count = 12 counts, 4 steps, whole units (x256), velocity reset first
    assert_eq!(r.turn_by(1, true), 4 * 256);
}

#[test]
fn the_sample_slot_class_locks_after_each_step() {
    // 4 counts a step, raw slots; the dead zone takes two events (48 -> 36 -> 24), a step charges 48 and four events (72 -> 24) are swallowed
    let mut r = Rig::new(X3);
    assert_eq!(r.run(&[4, 4, 4, 4, 4, 4, 4, 4]), [0, 0, 1, 0, 0, 0, 0, 1]);
}

#[test]
fn a_word_scale_makes_the_stock_units_module_words() {
    // the slot row holds whole slots: with a scale of 256 a step is one slot of a unit * 256 word, the lockout and the counts are unchanged
    let mut r = Rig::new(X3.with_word_scale(256));
    assert_eq!(
        r.run(&[4, 4, 4, 4, 4, 4, 4, 4]),
        [0, 0, 256, 0, 0, 0, 0, 256]
    );
    // a class whose row holds words keeps its resolution: scale 1 is the default
    let mut a = Rig::new(A.with_word_scale(1)).open(8);
    assert_eq!(a.turn(1), 1);
}

#[test]
fn a_turn_saturates_at_the_range_ends() {
    let mut top = Rig::new(B).open(8);
    top.value = MAX - 100;
    assert_eq!(top.run(&[3, 3]), [100, 0]);
    assert_eq!(top.value, MAX);
    let mut bottom = Rig::new(B).open(-8);
    bottom.value = MIN + 100;
    assert_eq!(bottom.run(&[-3, -3]), [-100, 0]);
    assert_eq!(bottom.value, MIN);
}

#[test]
fn a_value_outside_the_range_comes_back_in_on_a_step() {
    let mut r = Rig::new(B).open(8);
    // the stock setter adds, then saturates to the row's range: the word 0x4000 against 0 ..= 15 units comes back to 15
    r.value = 0x4000;
    let next = r.knob.turn(0, &B, 3, false, r.value, 0..=15 << 8);
    assert_eq!(next, 15 << 8);
}

#[test]
fn no_counts_and_a_part_step_leave_the_word_as_it_is() {
    let mut k = KnobMotion::new();
    assert_eq!(k.turn(0, &B, 0, false, 0x0180, 0..=15 << 8), 0x0180);
    assert_eq!(k.stamp(), 0);
    // a fractional word steps by whole units from its raw value (a CC or LFO set 1.5)
    let mut r = Rig::new(B).open(8);
    r.value = 0x0180;
    assert_eq!(r.turn(3), 256);
    assert_eq!(r.value, 0x0280);
    // the value is a whole i32: it is not cut to a halfword
    assert_eq!(k.turn(0, &B, 0, false, -0x0200, -5 << 8..=5 << 8), -0x0200);
    assert_eq!(k.turn(0, &B, 0, false, 100_000, 0..=200_000), 100_000);
}

#[test]
fn every_turn_arms_the_countdown_and_it_ends_after_forty_ticks() {
    let mut r = Rig::new(B);
    r.turn(1); // swallowed, still a turn
    assert_eq!(r.knob.stamp(), 40);
    r.ticks(39);
    assert_eq!(r.knob.stamp(), 1);
    assert!(r.knob.turning(r.now));
    r.ticks(1);
    assert_eq!(r.knob.stamp(), 0);
    assert!(!r.knob.turning(r.now));
    r.ticks(1);
    assert_eq!(r.knob.stamp(), 0);
    // a new turn restarts it
    r.turn(1);
    r.ticks(10);
    r.turn(1);
    assert_eq!(r.knob.stamp(), 40);
}

#[test]
fn a_knob_at_rest_is_not_turning() {
    assert!(!KnobMotion::new().turning(1_000_000));
}

#[test]
fn the_placeholder_steps_a_unit_a_count_once_the_dead_zone_is_past() {
    let mut r = Rig::new(TurnCurve::placeholder()).open(8);
    assert_eq!(r.run(&[1, -1, 3]), [256, -256, 3 * 256]);
}

#[test]
fn a_digikit_feel_steps_from_rest_and_a_stock_feel_still_swallows() {
    let mut detent = KnobMotion::new();
    assert_eq!(detent.turn(0, &TurnCurve::detent(), 1, false, 3, 0..=16), 4);
    let mut stock = KnobMotion::new();
    assert_eq!(
        stock.turn(0, &TurnCurve::placeholder(), 1, false, 3, 0..=4096),
        3
    );
}

/// The stock timing is unchanged by moving the time into the knob: one timeline of events at block clock readings, with what each does as the old per-100 ms settle ticks
/// gave it (the numbers come from that code, a settle call per whole 100 ms of the readings). Each row: the change of the value, the velocity, the bucket and the residue after.
#[test]
fn the_stock_timeline_gives_the_numbers_of_the_settle_tick_it_replaced() {
    type Row = (i32, i32, i32, i32);
    const EVENTS: [(u32, i32); 14] = [
        (0, 8),
        (10, 12),
        (40, 12),
        (160, 12),
        (170, 12),
        (175, 12),
        (460, 6),
        (470, 6),
        (480, 12),
        (900, 3),
        (1000, 3),
        (1010, 3),
        (6000, 12),
        (6001, 12),
    ];
    let cases: [(TurnCurve, [Row; 14]); 3] = [
        (
            B,
            [
                (0, 0, 24, 0),
                (1024, 1, 24, 0),
                (1024, 2, 24, 0),
                (0, 1, 0, 0),
                (1024, 2, 0, 0),
                (2048, 3, 0, 0),
                (512, 1, 2, 0),
                (512, 1, 2, 0),
                (1024, 2, 2, 0),
                (256, 0, 5, 0),
                (256, 0, 5, 0),
                (256, 0, 5, 0),
                (0, 0, 3, 0),
                (1024, 1, 3, 0),
            ],
        ),
        (
            D,
            [
                (0, 0, 24, 0),
                (512, 0, 72, 0),
                (0, 0, 36, 0),
                (0, 0, 1, 0),
                (512, 0, 49, 0),
                (0, 0, 13, 0),
                (256, 0, 63, 0),
                (0, 0, 45, 0),
                (0, 0, 9, 0),
                (0, 0, 12, 3),
                (256, 0, 60, 0),
                (0, 0, 51, 0),
                (0, 0, 15, 0),
                (512, 0, 63, 0),
            ],
        ),
        (
            X3,
            [
                (0, 0, 24, 0),
                (3, 0, 72, 0),
                (0, 0, 36, 0),
                (0, 0, 1, 0),
                (3, 0, 49, 0),
                (0, 0, 13, 0),
                (1, 0, 63, 0),
                (0, 0, 45, 0),
                (0, 0, 9, 0),
                (0, 0, 12, 3),
                (1, 0, 60, 0),
                (0, 0, 51, 0),
                (0, 0, 15, 0),
                (3, 0, 63, 0),
            ],
        ),
    ];
    for (curve, expected) in cases {
        let mut knob = KnobMotion::new();
        let mut value = 0;
        for ((now, counts), want) in EVENTS.into_iter().zip(expected) {
            let next = knob.turn(now, &curve, counts, false, value, MIN..=MAX);
            let got = (next - value, knob.velocity(), knob.bucket(), knob.residue());
            assert_eq!(got, want, "at {now} with {counts} counts");
            value = next;
        }
    }
}

#[test]
fn a_long_pause_or_a_wrapped_reading_settles_a_knob_fully_and_restarts_its_periods() {
    let mut r = Rig::new(B).open(8);
    r.run(&[12, 12, 12]);
    assert_ne!(r.knob.velocity(), 0);
    // a reading far past the turn (or behind it, which a wrapping difference cannot tell): everything settled, the periods counted from this reading
    r.now = r.now.wrapping_add(u32::MAX / 2);
    r.knob.settle_to(r.now);
    assert_eq!(
        (r.knob.velocity(), r.knob.stamp(), r.knob.bucket()),
        (0, 0, 48)
    );
    r.turn(1);
    r.ticks(40);
    assert_eq!(r.knob.stamp(), 0);
}

/// The old model: one shared clock ticks every knob once per boundary of the 100 ms grid (a multiple of 150 blocks) crossed between two calls, then the event runs without settling.
/// The new one settles each knob from the readings it is given. The same timeline gives the same state after every event, for turns at any distance from the grid (190 blocks
/// apart is one boundary or two, whichever the grid says).
#[test]
fn the_per_knob_settle_equals_the_old_shared_tick_on_the_same_timeline() {
    for curve in [B, D, X3, A] {
        for offset in [0u32, 1, 74, 149, 150, 151] {
            let (mut new, mut old) = (KnobMotion::new(), KnobMotion::new());
            let (mut new_value, mut old_value) = (0i32, 0i32);
            let mut last = offset;
            let mut now = offset;
            let mut seed = 12345u32;
            for _ in 0..300 {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                now += (seed >> 8) % 700;
                let counts = ((seed >> 4) % 25) as i32 - 12;
                let coarse = seed & 1 == 0;
                for _ in 0..(now / SETTLE_BLOCKS - last / SETTLE_BLOCKS).min(64) {
                    old.settle();
                }
                last = now;
                let word = old.filter_for_test(&curve, counts, coarse);
                old_value = (old_value + word).clamp(MIN, MAX);
                new_value = new.turn(now, &curve, counts, coarse, new_value, MIN..=MAX);
                assert_eq!(new_value, old_value, "value at {now}");
                assert_eq!(
                    (new.velocity(), new.bucket(), new.stamp(), new.residue()),
                    (old.velocity(), old.bucket(), old.stamp(), old.residue()),
                    "state at {now}, offset {offset}"
                );
            }
        }
    }
}
