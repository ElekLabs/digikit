//! The one walker of the chord tests: every control role against every possible flag combination, through a behaviour, compared with its chord list.

use crate::{Chord, Control, ControlEvent, EventFlags};

/// Every control role, two indices for the roles that have one.
pub(crate) const ROLES: &[Control] = &[
    Control::Up,
    Control::Down,
    Control::Left,
    Control::Right,
    Control::Yes,
    Control::No,
    Control::Func,
    Control::Settings,
    Control::LevelPush,
    Control::Trig(0),
    Control::Trig(9),
    Control::Page(0),
    Control::Page(4),
    Control::EncoderClick(0),
    Control::EncoderClick(7),
    Control::Level,
    Control::Data(0),
    Control::Data(5),
    Control::Other,
];

/// The page keys, for a behaviour the owner feeds page keys only.
pub(crate) const PAGE_KEYS: &[Control] = &[Control::Page(0), Control::Page(4)];

/// The flag combinations of a real key: down (with FUNC, with repeat), a release with the tap flag, a release without. A release never repeats or carries the tap with down.
fn flag_words() -> impl Iterator<Item = u8> {
    (0..16u8)
        .map(|n| {
            let bit = |i: u8, flag: u8| if n & (1 << i) != 0 { flag } else { 0 };
            bit(0, EventFlags::DOWN)
                | bit(1, EventFlags::FUNC)
                | bit(2, EventFlags::REPEAT)
                | bit(3, EventFlags::TAP)
        })
        .filter(|w| {
            let down = w & EventFlags::DOWN != 0;
            let repeat = w & EventFlags::REPEAT != 0;
            let tap = w & EventFlags::TAP != 0;
            (down || !repeat) && !(down && tap)
        })
}

/// Walk `roles` x the flag words (and a plain and a pushed turn for the encoders) through `acts`, which builds the behaviour in the state it is tested in, applies the event
/// and says whether the behaviour acted on it. Each event must act exactly when a chord in `chords` matches it.
pub(crate) fn assert_chords(
    chords: &[Chord],
    roles: &[Control],
    mut acts: impl FnMut(&ControlEvent) -> bool,
) {
    let mut check = |event: ControlEvent| {
        let listed = chords.iter().any(|c| c.matches(&event));
        assert_eq!(acts(&event), listed, "event {event:?}");
    };
    for &role in roles {
        for word in flag_words() {
            check(ControlEvent::key(role, EventFlags::from_bits(word)));
        }
        if matches!(role, Control::Level | Control::Data(_)) {
            for pushed in [false, true] {
                check(ControlEvent::turn(role, 12, false, pushed));
            }
        }
    }
}
