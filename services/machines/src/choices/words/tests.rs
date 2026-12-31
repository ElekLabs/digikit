use super::{ChoiceTable, ChoiceWords};
use crate::choices::{MirrorRows, TrackType};

const ROW: usize = 8;
/// Two tracks, a header of two words, the machine types behind the second row.
static ROWS: MirrorRows = MirrorRows {
    tracks: 2,
    row_words: ROW as u32,
    header_words: 2,
    types: TrackType::Byte { at: 0, stride: 1 },
};
const FIRST: u8 = 8;

/// One block of the copy over rows whose input is 100 + i, output and state 0, with the machine types `types`.
fn run(words: &ChoiceWords<'_>, types: [u8; 2]) -> ([u16; 2 * ROW], [u32; 2 * ROW]) {
    let input: [u16; 2 * ROW] = core::array::from_fn(|i| 100 + i as u16);
    let (mut output, mut state) = ([0u16; 2 * ROW], [0u32; 2 * ROW]);
    // SAFETY: the arrays hold two rows of the layout
    unsafe {
        words.copy(
            input.as_ptr(),
            output.as_mut_ptr(),
            state.as_mut_ptr(),
            types.as_ptr(),
        )
    };
    (output, state)
}

#[test]
fn a_machines_choices_go_whole_to_its_track_and_every_other_word_stays() {
    let table = ChoiceTable::new();
    let words = ChoiceWords::over(&table);
    words.take(Some(&ROWS), u32::from(FIRST), 1, &[0, 3]);
    let (output, state) = run(&words, [3, FIRST + 1]);
    let mut want = [0u16; 2 * ROW];
    for i in [ROW + 2, ROW + 2 + 3] {
        want[i] = 100 + i as u16;
    }
    assert_eq!(output, want);
    assert_eq!(state, want.map(|v| u32::from(v) << 16));
}

#[test]
fn a_track_of_a_stock_machine_or_of_a_freed_type_is_not_touched() {
    let table = ChoiceTable::new();
    let words = ChoiceWords::over(&table);
    assert_eq!(
        run(&words, [FIRST, FIRST]).0,
        [0; 2 * ROW],
        "nothing taken yet"
    );
    words.take(Some(&ROWS), u32::from(FIRST), 0, &[0]);
    assert_eq!(run(&words, [0, 4]).0, [0; 2 * ROW], "stock types");
    words.give_back(0);
    assert_eq!(run(&words, [FIRST, FIRST]).0, [0; 2 * ROW]);
}
