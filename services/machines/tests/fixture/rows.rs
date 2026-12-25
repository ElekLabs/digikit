//! The voice rows of the service as the suite compares them: what a release may leave (MISSING placeholders) and the rows of two loads in one order.
use dkrt_abi::dsp::{FREE_TYPE, ROW_WORDS, WIN_VOICES};
use dkrt_svc_machines::voices::voice_rows::RowsImage;
use dkrt_test_support::FakeCore;

use super::probe::{numbers, row_table, rows_owned_by};

/// The type word of each of the four voice rows of the image (`image` gives `dyndsp_info` first row 2): the word that frees a row.
pub const ENABLE: [(u32, u32, u32); 4] = [
    (WIN_VOICES, ROW_WORDS * 2, FREE_TYPE),
    (WIN_VOICES, ROW_WORDS * 3, FREE_TYPE),
    (WIN_VOICES, ROW_WORDS * 4, FREE_TYPE),
    (WIN_VOICES, ROW_WORDS * 5, FREE_TYPE),
];

/// The row bytes an unload leaves (docs/plans/extension-model.md E5d): the voice row of an absent module whose number the sticky map holds stays as a MISSING placeholder.
/// Only the bytes of such a row are accepted: the owner byte `PLACEHOLDER_OWNER`, the row's type (a held number) and the placeholder pc; `reset_row` clears every other word.
/// The offsets are those of `RowsImage`.
pub fn kept_rows(_core: &FakeCore, off: usize, value: u8) -> bool {
    use core::mem::offset_of;
    use dkrt_abi::dsp::{MAX_ROWS, PLACEHOLDER_OWNER, PLACEHOLDER_PC};
    let d = row_table();
    let row_of = |base: usize, size: usize| {
        (off >= base && off < base + size * MAX_ROWS)
            .then(|| ((off - base) / size, (off - base) % size))
    };
    if let Some((r, _)) = row_of(offset_of!(RowsImage, row_owner), 1) {
        return d.row_owner[r] == PLACEHOLDER_OWNER && value == PLACEHOLDER_OWNER;
    }
    if let Some((r, i)) = row_of(offset_of!(RowsImage, row_type), 4) {
        return d.row_owner[r] == PLACEHOLDER_OWNER
            && numbers().holds(d.row_type[r])
            && value == d.row_type[r].to_ne_bytes()[i];
    }
    if let Some((r, i)) = row_of(offset_of!(RowsImage, row_pc), 4) {
        return d.row_owner[r] == PLACEHOLDER_OWNER && value == PLACEHOLDER_PC.to_ne_bytes()[i];
    }
    false
}

/// The bytes of the rows now, as the suite compares them.
pub fn bytes() -> Vec<u8> {
    bytes_of(&row_table())
}

/// The values the service keeps outside its owner back to their start: the published view, the guard's memory and the key capture.
pub fn reset_shared() {
    dkrt_svc_machines::published::reset();
    dkrt_svc_machines::voices::voice_faults::reset();
    dkrt_svc_machines::controls::key_capture::reset();
}

/// The voice rows of a snapshot's bytes.
pub fn rows_of(bytes: &[u8]) -> RowsImage {
    assert_eq!(bytes.len(), core::mem::size_of::<RowsImage>());
    unsafe { core::ptr::read_unaligned(bytes.as_ptr() as *const RowsImage) }
}

pub fn bytes_of(v: &RowsImage) -> Vec<u8> {
    unsafe {
        core::slice::from_raw_parts(
            v as *const RowsImage as *const u8,
            core::mem::size_of::<RowsImage>(),
        )
    }
    .to_vec()
}

/// The rows with each MISSING placeholder voice row as a free row (owner 0, type `FREE_TYPE`, every other field 0): what a comparison of services that park rows of
/// absent modules leaves of the row bytes that are not the module's own.
pub fn without_placeholders(bytes: &[u8]) -> Vec<u8> {
    let mut d = rows_of(bytes);
    for k in 0..dkrt_abi::dsp::MAX_ROWS {
        if d.row_owner[k] == dkrt_abi::dsp::PLACEHOLDER_OWNER {
            d.row_owner[k] = 0;
            d.row_type[k] = FREE_TYPE;
            d.row_pc[k] = 0;
            d.row_rng[k] = [0; 8];
            d.row_pub[k] = 0;
            d.row_note_on[k] = 0;
            d.row_state_base[k] = 0;
            d.row_stride[k] = 0;
            d.row_clear[k] = 0;
            d.row_latched[k] = 0;
        }
    }
    bytes_of(&d)
}

/// The voice rows in the order of their types (free rows last), with the row masks of the records following: a module loaded beside a parked row has its row at another
/// index than the same module loaded alone, and its words are compared by type.
pub fn by_type(bytes: &[u8]) -> Vec<u8> {
    let d = rows_of(bytes);
    let mut order: Vec<usize> = (0..dkrt_abi::dsp::MAX_ROWS).collect();
    order.sort_by_key(|k| (d.row_type[*k], *k));
    let mut n = rows_of(bytes);
    for (i, k) in order.iter().enumerate() {
        n.row_type[i] = d.row_type[*k];
        n.row_pc[i] = d.row_pc[*k];
        n.row_rng[i] = d.row_rng[*k];
        n.row_owner[i] = d.row_owner[*k];
        n.row_pub[i] = d.row_pub[*k];
        n.row_note_on[i] = d.row_note_on[*k];
        n.row_state_base[i] = d.row_state_base[*k];
        n.row_stride[i] = d.row_stride[*k];
        n.row_clear[i] = d.row_clear[*k];
        n.row_latched[i] = d.row_latched[*k];
    }
    for r in 0..n.mod_rows.len() {
        let mut m = 0;
        for (i, k) in order.iter().enumerate() {
            if d.mod_rows[r] & (1 << k) != 0 {
                m |= 1 << i;
            }
        }
        n.mod_rows[r] = m;
    }
    bytes_of(&n)
}

/// Voice rows that are MISSING placeholders in the bytes.
pub fn placeholder_rows(bytes: &[u8]) -> usize {
    rows_of(bytes)
        .row_owner
        .iter()
        .filter(|o| **o == dkrt_abi::dsp::PLACEHOLDER_OWNER)
        .count()
}

/// (placeholder voice rows, numbers the map holds that no module has): the rows of absent modules are parked for held numbers only.
pub fn absent_rows(core: &FakeCore) -> (usize, usize) {
    let d = row_table();
    let rows = rows_owned_by(core, dkrt_abi::dsp::PLACEHOLDER_OWNER).len();
    let held = (0..dkrt_sdk::sel::MAP_N)
        .map(|i| numbers().number_at(i))
        .filter(|t| {
            *t != 0
                && !(0..dkrt_abi::dsp::MAX_ROWS).any(|k| {
                    d.row_owner[k] != 0
                        && d.row_owner[k] != dkrt_abi::dsp::PLACEHOLDER_OWNER
                        && d.row_type[k] == *t as u32
                })
        })
        .count();
    (rows, held)
}
