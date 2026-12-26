use super::*;
use crate::type_numbers::State;
use dkrt_test_support::FakeCore;

/// The type word of a voice row: the last word of its publication, which makes a fresh row live.
const TYPE_WORD: u32 = 0;
/// The adapter's state since the load (which tracks it has zeroed): a stale value plays a stereo voice from another load's state.
const ZEROED_WORD: u32 = 23;

/// A DT2 core with the DSP's voice registry (rows from 2, four of them) and numbers over a table of the test's own.
fn fixture() -> (FakeCore, TypeNumbers) {
    let mut core = FakeCore::new();
    core.device = dkrt_abi::profiles::DT2.id;
    core.set_dyndsp(0x1_0000, 2, 4);
    let table = std::boxed::Box::leak(std::boxed::Box::new(State::new()));
    (core, TypeNumbers::new(table))
}

/// Claim the rows of module record 0 for voices of the pinned types `types`.
fn claim(voices: &mut Voices, core: &FakeCore, numbers: &TypeNumbers, types: &[u32]) {
    let mut section = std::vec![0u8; VOICE_V3 as usize * types.len()];
    for (i, t) in types.iter().enumerate() {
        let at = VOICE_V3 as usize * i + VOICE_TYPE as usize;
        section[at..at + 4].copy_from_slice(&t.to_be_bytes());
    }
    let mut job = Job::empty();
    job.voices = section.as_ptr();
    job.vstride = VOICE_V3;
    job.nvoice = types.len() as u32;
    let mut c = Claim {
        rec: 0,
        job: &mut job,
        base: L2_BYTE_BASE,
        byte_shift: 0,
        state_at: 0,
    };
    // SAFETY: the voice entries lie in `section`, which outlives the call
    unsafe { voices.claim(core, &RowTable::CLOSED, numbers, &mut c) };
}

/// The words the publication of module record 0 writes, in order.
fn publication(voices: &mut Voices, core: &FakeCore) -> std::vec::Vec<(u32, u32)> {
    let mut words = std::vec::Vec::new();
    let mut step = 0;
    loop {
        let mut want = step;
        // SAFETY: the core gives the image's table
        let Some(w) = (unsafe { voices.next_word(core, 0, &mut want, true) }) else {
            return words;
        };
        words.push((w.word, w.value));
        step += 1;
    }
}

/// The stereo adapter keeps which tracks it has zeroed in word 23 of the row. Every publication clears it before the type word, over a fresh row and over the
/// placeholder of the same type, at every load, reload and replacement: a row the DSP runs with the last load's word would skip the zeroing of its state.
#[test]
fn a_row_over_a_placeholder_and_a_fresh_one_both_clear_word_23_before_the_type_is_written() {
    let (core, numbers) = fixture();
    let mut voices = Voices::new();
    // type 16 has a placeholder (its module is gone), type 17 has no row
    // SAFETY: the core gives the image's table
    assert_eq!(unsafe { voices.park_missing(&core, 16) }, Some(true));
    claim(&mut voices, &core, &numbers, &[16, 17]);
    assert_eq!(
        (voices.row_of(0, 16), voices.row_of(0, 17)),
        (Some(0), Some(1))
    );
    let words = publication(&mut voices, &core);
    for row in 0..2u32 {
        let base = ROW_WORDS * (2 + row);
        let at = |offset: u32| words.iter().position(|(w, _)| *w == base + offset);
        let (zeroed, typed) = (at(ZEROED_WORD), at(TYPE_WORD));
        assert_eq!(zeroed.map(|i| words[i].1), Some(0), "row {row}");
        assert!(zeroed < typed, "row {row}: {words:x?}");
    }
}
