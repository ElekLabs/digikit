//! Giving rows back: `remove_machines` and `remove_parameters` free the machine, page and parameter rows of a module; `reset_machine_row` hides one machine row and resets it to a gap row or a MISSING placeholder.
use crate::controls::click_queue::ClickQueue;
use crate::native_page::PageTable;
use crate::registry::{mach_owner, machine_text, Glyphs, KNOBS, MAX_MACH, MAX_PAGE, MAX_PARAM};
use crate::type_numbers::TypeNumbers;
use crate::voices::Voices;
use dkrt_abi::core_api::CoreApi;
#[cfg(not(target_arch = "m68k"))]
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::mem::iw;
use dkrt_svc_rows::rows_info::{w, RegState, MACH_TEXT};

/// The long and short names of the MISSING placeholder of a machine type whose module is not there.
const MISSING_LONG: [u8; MACH_TEXT] = *b"MISSING\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0";
const MISSING_SHORT: [u8; MACH_TEXT] = *b"MISS\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0";

/// Machine row `k` given back to the table: a MISSING placeholder the service holds while its module is not there (`missing`), else a free row, the table's vacant value (a gap row).
/// The placeholder shows MISSING / MISS where the page or the track label names the type and is hidden from the list (an empty list name), and the DSP gets its own number, which no
/// engine has (the voice row of the module, parked as a placeholder, makes it silent: `Voices::clear`). Its strings are the row's own buffers, which the module's next load
/// overwrites. A row a module leases is parked at once (its stop no longer vacates it); a free one is held; anything else is released.
pub(crate) unsafe fn reset_machine_row<C: CoreApi>(
    core: &C,
    s: &mut RegState,
    inf: *const u32,
    k: usize,
    missing: bool,
) {
    let t = iw(inf, w::M_DYN0) + k as u32;
    if !missing {
        // a free row has no descriptor strings of its own (they were this service's buffers): the table's vacant row is the gap row
        let _ = s.types.release(core, t);
        return;
    }
    let (long, short) = machine_text(s, k, MISSING_LONG.as_ptr(), MISSING_SHORT.as_ptr(), false);
    // the addresses of the row's own name buffers, as the firmware's tables hold them: on the device the pointer values (the code stays what it was: the compiler lays this function out
    // differently when the words come through `DevAddr`), on the host the addresses of the test's map
    #[cfg(target_arch = "m68k")]
    let (name, sname) = (
        // ast-grep-ignore: no-raw-device-address -- m68k branch: through DevAddr the compiler allocates registers differently (2 bytes more code in the machines objects)
        s.s.mach_name[k].as_ptr() as u32,
        // ast-grep-ignore: no-raw-device-address -- m68k branch, as above
        s.s.mach_short[k].as_ptr() as u32,
    );
    #[cfg(not(target_arch = "m68k"))]
    let (name, sname) = (
        DevAddr::of_ptr(s.s.mach_name[k].as_ptr()).get(),
        DevAddr::of_ptr(s.s.mach_short[k].as_ptr()).get(),
    );
    let row = crate::type_numbers::type_tables::lower(
        core,
        inf,
        &s.params,
        &crate::type_numbers::type_tables::Machine {
            clone: 0,
            pos: crate::type_numbers::type_tables::gap_position(core, inf),
            own: 1,
            long,
            short,
            sname,
            name: iw(inf, w::EMPTY),
            fields: &[0; KNOBS][..(iw(inf, w::KNOBS) as usize).min(KNOBS)],
            level: 10,
            names: (name, sname),
            knob_codes: &[],
            placeholder: true,
        },
    );
    if s.types.consumer(core, t) != 0 {
        let _ = s.types.park(core, t, &row);
    } else {
        // a free row is held; a row already held keeps the placeholder it has (it was written here with this row's own buffers, so a rewrite would write the same bytes): the row
        // is never vacant between the two
        let _ = s.types.hold(core, t, t, &row);
    }
}

/// Give back the machine rows `owner` filled (hidden, then reset to a gap row, or to the MISSING placeholder during a reload), then its pages. `row_removed(k, hold)` tells
/// the caller's parking state about each machine row given back (`Parking::row_removed`). `remove_parameters` follows.
pub(crate) unsafe fn remove_machines<C: CoreApi>(
    core: &C,
    s: &mut RegState,
    numbers: &TypeNumbers,
    voices: &Voices,
    owner: u8,
    mut row_removed: impl FnMut(usize, bool),
    pages: &mut PageTable,
) {
    let inf = dkrt_svc_rows::rows_info(core);
    if inf.is_null() {
        return;
    }
    let mut k = 0;
    while k < MAX_MACH {
        if mach_owner(core, &s.types, k) == owner {
            // an absent module reads MISSING and plays silence while its number is in the sticky map (E5d), and during a reload; a pinned number is a gap row after the reload
            let t = iw(inf, w::M_DYN0) + k as u32;
            pages.remove(t); // callbacks must go before code/strings can be released
            let held = numbers.holds(t);
            // MISSING only while a parked voice row makes it silent (`dsp_clear` ran before this `remove`); otherwise the gap row, and `park_absent` writes MISSING once it
            // has parked a row
            let missing = (held || core.live_op() != 0) && voices.has_parked_row(t);
            reset_machine_row(core, s, inf, k, missing);
            row_removed(k, missing && !held);
            voices.publish(core, &s.types);
        }
        k += 1;
    }
    // pages: the row goes back to the table's vacant value, which names no machine
    k = 0;
    while k < MAX_PAGE {
        let at = s.pages.first() + k as u32;
        if s.pages.consumer(core, at) == owner {
            let _ = s.pages.release(core, at);
        }
        k += 1;
    }
}

/// Give back the parameter rows of `owner`, after its machine rows and pages (`remove_machines`).
pub(crate) unsafe fn remove_parameters<C: CoreApi>(
    core: &C,
    s: &mut RegState,
    owner: u8,
    slots: &mut ClickQueue,
    glyphs: &mut Glyphs,
) {
    if dkrt_svc_rows::rows_info(core).is_null() {
        return;
    }
    // parameters: the click state and the glyph go; the table row of a stopped module (and its registry row of core/rows) is vacated by the lifecycle (`vacate_consumer`) after this call
    let mut k = 0;
    while k < MAX_PARAM {
        if s.params.consumer(core, s.params.first() + k as u32) == owner {
            slots.set(k, 0);
            glyphs.set(s.params.first() + k as u32, 0, 0, 0); // a dropped glyph: the module's image is going
        }
        k += 1;
    }
}
