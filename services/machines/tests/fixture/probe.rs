//! What a test reads of the owner and the link of a `Lifecycle` it drives.
use super::{MachinesRecipe, DYN_TYPE_FIRST};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::{I_VFIRST, ROW_WORDS, WIN_VOICES};
use dkrt_abi::mem::FwMem;
use dkrt_svc_machines::machines::Machines;
use dkrt_svc_machines::type_numbers::TypeNumbers;
use dkrt_svc_machines::voices::dsp::dyndsp;
use dkrt_svc_machines::voices::voice_rows::{RowsImage, VoiceRows};
use dkrt_svc_rows::rows_info::{w, RegState};
use dkrt_test_support::contract::{Lifecycle, Module};
use dkrt_test_support::{subject, FakeCore, Provided};

/// The registry state of the owner the suite's driver started: the parameter table, the owners of the page rows, and the strings the firmware's rows point at. The owner lives as long as the
/// `Lifecycle` of the test that calls this, and nothing changes it while the test reads.
pub fn reg() -> &'static RegState {
    // SAFETY: the instance is the driver's, live while the test's `Lifecycle` is; the test is the only caller of the owner then
    subject::<Machines, _>(|m| unsafe { &*(m.reg() as *const RegState) })
}

/// The type numbers of the owner the suite's driver started (as `reg`).
pub fn numbers() -> &'static TypeNumbers {
    // SAFETY: as `reg`
    subject::<Machines, _>(|m| unsafe { &*(m.numbers() as *const TypeNumbers) })
}

/// A copy of the voice rows of the owner the suite's driver started.
pub fn row_table() -> RowsImage {
    subject::<Machines, _>(|m| m.voices().rows().image())
}

/// The voice rows of that owner, to seed (`VoiceRows::load`).
pub fn with_rows<R>(f: impl FnOnce(&mut VoiceRows) -> R) -> R {
    subject::<Machines, _>(|m| f(m.voices_mut().rows_mut()))
}

/// A pointer into the owner as a snapshot holds it (`OWNER_PTR_TAG | offset in the owner`): the words of the firmware's rows that point at strings of the owner.
pub fn tagged(address: usize) -> u32 {
    let base = subject::<Machines, _>(|m| (m as *mut Machines).addr());
    dkrt_test_support::contract::OWNER_PTR_TAG | (address - base) as u32
}

/// The last word written to (window, word) on the link, `None` when none was.
fn link_word(core: &FakeCore, win: u32, word: u32) -> Option<u32> {
    core.link
        .borrow()
        .t
        .wire
        .iter()
        .rev()
        .find(|w| w.win == win && w.dst == word)
        .map(|w| u32::from_le_bytes([w.bytes[0], w.bytes[1], w.bytes[2], w.bytes[3]]))
}

pub fn voice_row_word(core: &FakeCore, row: usize, word: u32) -> Option<u32> {
    let first = unsafe { dkrt_abi::mem::iw(dyndsp(core), I_VFIRST) };
    link_word(core, WIN_VOICES, ROW_WORDS * (first + row as u32) + word)
}

pub fn rows_owned_by(_core: &FakeCore, owner: u8) -> Vec<usize> {
    (0..dkrt_abi::dsp::MAX_ROWS)
        .filter(|k| row_table().row_owner[*k] == owner)
        .collect()
}

/// The sticky map forgets every number, then holds those of `mods` only (a boot that does not know the module, or a number the map dropped): the settings key is zeroed and
/// `settle` runs over `mods`.
pub fn forget_numbers_but(l: &Lifecycle<Provided<MachinesRecipe>>, mods: &[&Module]) {
    l.core
        .settings
        .borrow_mut()
        .retain(|(k, _)| k.as_slice() != dkrt_svc_machines::type_numbers::SETTING);
    l.settle_over(mods);
}

/// The machine row of the first run-time type: (its list name is empty, its long name reads MISSING, own_dsp is 1).
pub fn missing_row(core: &FakeCore) -> (bool, bool, bool) {
    let s = &reg().s;
    let inf = unsafe { dkrt_svc_rows::rows_info(core) };
    let (empty, own, name) = unsafe {
        let row = dkrt_abi::mem::iw(inf, w::M_ROWS)
            + (DYN_TYPE_FIRST - dkrt_abi::mem::iw(inf, w::M_FIRST))
                * dkrt_abi::mem::iw(inf, w::M_ROW_SIZE);
        (
            dkrt_abi::mem::iw(inf, w::EMPTY),
            core.rd(row + dkrt_abi::mem::iw(inf, w::O_OWN)),
            core.rd(row + dkrt_abi::mem::iw(inf, w::O_NAME)),
        )
    };
    (name == empty, s.mach_name[0][0] == b'M', own == 1)
}
