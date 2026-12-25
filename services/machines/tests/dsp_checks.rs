//! The DSP section checks of a load (`voices/dsp`): which voice rows and types count as taken.
mod fixture;

use dkrt_abi::profiles::DT2;
use dkrt_test_support::contract::Lifecycle;
use dkrt_test_support::Driver;
use dkrt_test_support::Provided;
pub use fixture::file::*;
use fixture::*;

#[test]
fn a_placeholder_is_a_free_row_for_a_real_load() {
    use dkrt_abi::dsp::{DspSec, VOICE_TYPE, VOICE_V3};
    use dkrt_test_support::contract::locked;
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<MachinesRecipe>>::new(&f);
    assert_eq!(l.load(1, &f.b), dkrt_sdk::OK); // one row
    assert_eq!(l.load(0, &f.a), dkrt_sdk::OK); // one row, which the reload parks
    l.core.live_op.set(1);
    l.unload(0);
    // 4 rows: B's, A's placeholder, 2 free. A placeholder is free for any real load, so a file with 3 voices fits (whatever their types) and one with 4 does not
    let check = |keys: &[u32]| {
        let n = keys.len() as u32;
        let mut bytes = vec![0u8; VOICE_V3 as usize * keys.len()];
        for (i, k) in keys.iter().enumerate() {
            let at = VOICE_V3 as usize * i + VOICE_TYPE as usize;
            bytes[at..at + 4].copy_from_slice(&k.to_be_bytes());
        }
        let sec = DspSec {
            s: bytes.as_ptr(),
            version: 5,
            size: bytes.len() as u32,
            image_size: 0,
            image_off: 0,
            reloc_off: 0,
            nreloc: 0,
            import_off: 0,
            nimport: 0,
            voice_off: 0,
            nvoice: n,
            fx_off: 0,
            nfx: 0,
            vstride: VOICE_V3,
            bank_off: 0,
        };
        l.core.boot_index.set(0);
        let r = unsafe { l.driver.dsp_check_rows(&l.core, &sec) };
        l.core.boot_index.set(u32::MAX);
        r
    };
    assert_eq!(check(&[KEY_A, 0x00dd_0000, 0x00ee_0000]), dkrt_sdk::OK);
    assert_eq!(
        check(&[0x00cc_0000, 0x00dd_0000, 0x00ee_0000]),
        dkrt_sdk::OK,
        "the placeholder of A is free for a voice of another type"
    );
    assert_eq!(
        check(&[0x00cc_0000, 0x00dd_0000, 0x00ee_0000, 0x00ff_0000]),
        dkrt_sdk::E_DSP_ROWS
    );
    unsafe { l.driver.live_done(&l.core) };
    l.core.live_op.set(0);
    l.unload(1);
}

/// The check of a new file that reloads module A (`reload_check` runs the DSP section checks while A is live): A's own voice type and rows are not "used by another module".
/// On the device this was `E_DSP_TYPE` for the reload of any machine with DSP. The phase names the module being reloaded (`CoreApi::live_op`: record index + 1).
#[test]
fn the_dsp_checks_of_a_reload_leave_the_module_being_replaced_out_of_used_by_another_module() {
    use dkrt_abi::dsp::{DspSec, VOICE_ENTRY, VOICE_TYPE, VOICE_V3};
    use dkrt_test_support::contract::locked;
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<MachinesRecipe>>::new(&f);
    assert_eq!(l.load(1, &f.b), dkrt_sdk::OK);
    assert_eq!(l.load(0, &f.a), dkrt_sdk::OK); // A holds a published voice row
    let sec_of = |keys: &[u32]| {
        let mut bytes = vec![0u8; VOICE_V3 as usize * keys.len()];
        for (i, k) in keys.iter().enumerate() {
            let at = VOICE_V3 as usize * i;
            bytes[at + VOICE_TYPE as usize..at + VOICE_TYPE as usize + 4]
                .copy_from_slice(&k.to_be_bytes());
            bytes[at + VOICE_ENTRY as usize..at + VOICE_ENTRY as usize + 4]
                .copy_from_slice(&0u32.to_be_bytes());
        }
        bytes
    };
    let run = |keys: &[u32], phase: u32, rows: bool| {
        let bytes = sec_of(keys);
        let sec = DspSec {
            s: bytes.as_ptr(),
            version: 5,
            size: bytes.len() as u32,
            image_size: 0x1000,
            image_off: 0,
            reloc_off: 0,
            nreloc: 0,
            import_off: 0,
            nimport: 0,
            voice_off: 0,
            nvoice: keys.len() as u32,
            fx_off: 0,
            nfx: 0,
            vstride: VOICE_V3,
            bank_off: 0,
        };
        l.core.boot_index.set(0); // the module being checked is at selection index 0: `reload_check` sets it as a load does
        l.core.live_op.set(phase);
        let r = unsafe {
            if rows {
                l.driver.dsp_check_rows(&l.core, &sec)
            } else {
                l.driver.dsp_check_types(&l.core, &sec)
            }
        };
        l.core.boot_index.set(u32::MAX);
        l.core.live_op.set(0);
        r
    };
    // the types: another module that takes A's type is refused; the reload of A is not
    assert_eq!(
        run(&[KEY_A], 0, false),
        dkrt_sdk::E_DSP_TYPE,
        "a second module with A's type is used by another module"
    );
    assert_eq!(
        run(&[KEY_A], 1, false),
        dkrt_sdk::OK,
        "the reload of A (owner 1) may use A's type"
    );
    assert_eq!(
        run(&[KEY_A], 2, false),
        dkrt_sdk::E_DSP_TYPE,
        "the reload of B does not make A's type free"
    );
    // the rows: 4 rows, B's and A's, 2 free. Three voices, one of A's type, fit through A's own row in a reload and do not otherwise
    let keys = [KEY_A, 0x00dd_0000, 0x00ee_0000];
    assert_eq!(run(&keys, 1, true), dkrt_sdk::OK, "A's row is taken over");
    assert_eq!(run(&keys, 0, true), dkrt_sdk::E_DSP_ROWS);
    assert_eq!(
        run(&[0x00cc_0000, 0x00dd_0000, 0x00ee_0000], 1, true),
        dkrt_sdk::E_DSP_ROWS,
        "no voice of A's type: no row to take over"
    );
    l.unload(0);
    l.unload(1);
}
