//! The voice row of a module that left: parked as a MISSING placeholder while the sticky map holds its number, freed otherwise, and taken back by its module.
mod fixture;

use dkrt_abi::dsp::FREE_TYPE;
use dkrt_abi::mem::FwMem;
use dkrt_abi::profiles::{DN2, DT2};
use dkrt_svc_rows::rows_info::w;
use dkrt_test_support::contract::Lifecycle;
use dkrt_test_support::Driver;
use dkrt_test_support::Provided;
pub use fixture::file::*;
use fixture::*;

#[test]
fn a_voice_row_of_an_absent_module_is_a_disabled_placeholder_that_keeps_its_type_while_the_map_holds_its_number(
) {
    use dkrt_abi::dsp::{PLACEHOLDER_OWNER, PLACEHOLDER_PC};
    use dkrt_test_support::contract::locked;
    let _g = locked();
    for dev in [DT2.id, DN2.id] {
        let f = fixture(dev);
        let l = Lifecycle::<Provided<MachinesRecipe>>::new(&f);
        assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
        let row = rows_owned_by(&l.core, 1)[0];
        let ty = row_table().row_type[row];
        assert_eq!(
            voice_row_word(&l.core, row, 0),
            Some(ty),
            "the row is published with its type"
        );
        l.core.live_op.set(1);
        l.unload(0);
        let d = row_table();
        assert_eq!(
            (d.row_owner[row], d.row_type[row], d.mod_rows[0]),
            (PLACEHOLDER_OWNER, ty, 0),
            "dev {dev}: parked, not freed"
        );
        // the DSP: the type word stays, the disabled word (10) names the type, the pc is the placeholder's
        assert_eq!(voice_row_word(&l.core, row, 0), Some(ty));
        assert_eq!(
            voice_row_word(&l.core, row, 10),
            Some(ty),
            "the dispatch renders a silent block for it"
        );
        assert_eq!(voice_row_word(&l.core, row, 1), Some(PLACEHOLDER_PC));
        // a placeholder row is no row in use in the CAPACITY figure (it gives way to a real load, so the planner counts it free): the device test reads that figure against the row masks
        let used = |l: &Lifecycle<Provided<MachinesRecipe>>| unsafe {
            dkrt_test_support::subject::<dkrt_svc_machines::machines::Machines, _>(|m| {
                m.voices().rows_counts(&l.core)
            })
            .1
        };
        assert_eq!(
            (used(&l), row_table().mod_rows[0]),
            (0, 0),
            "a parked row is not in use and in no module's row mask"
        );
        // the reload ended without the module: its number is in the sticky map, so the row stays parked (the module is absent: MISSING and silent, E5d)
        unsafe { l.driver.live_done(&l.core) };
        let d = row_table();
        assert_eq!((d.row_owner[row], d.row_type[row]), (PLACEHOLDER_OWNER, ty));
        assert_eq!(used(&l), 0);
        assert_eq!(rows_owned_by(&l.core, PLACEHOLDER_OWNER), vec![row]);
        assert_eq!(voice_row_word(&l.core, row, 10), Some(ty));
        // the number leaves the map (settings forgotten, a settle that does not name it): the next end of a reload frees the row, in the DSP too
        forget_numbers_but(&l, &[]);
        unsafe { l.driver.live_done(&l.core) };
        let d = row_table();
        assert_eq!((d.row_owner[row], d.row_type[row]), (0, FREE_TYPE));
        assert_eq!(used(&l), 0);
        assert_eq!(voice_row_word(&l.core, row, 0), Some(FREE_TYPE));
        assert_eq!(voice_row_word(&l.core, row, 10), Some(0));
    }
}

#[test]
fn a_plain_unload_parks_the_voice_row_and_shows_missing_while_the_map_holds_the_number() {
    use dkrt_abi::dsp::{PLACEHOLDER_OWNER, PLACEHOLDER_PC};
    use dkrt_test_support::contract::locked;
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<MachinesRecipe>>::new(&f);
    assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
    let row = rows_owned_by(&l.core, 1)[0];
    let ty = row_table().row_type[row];
    l.unload(0); // no reload runs: the unload of a module taken down from the menu, or the boot's failure path (`undo_early`)
    let d = row_table();
    assert_eq!(
        (d.row_owner[row], d.row_type[row]),
        (PLACEHOLDER_OWNER, ty),
        "a parked row, no free row"
    );
    assert_eq!(voice_row_word(&l.core, row, 0), Some(ty));
    assert_eq!(voice_row_word(&l.core, row, 10), Some(ty), "disabled");
    assert_eq!(voice_row_word(&l.core, row, 1), Some(PLACEHOLDER_PC));
    // the machine row reads MISSING and stays out of the list (empty list name), the DSP gets the row's own number
    assert_eq!(missing_row(&l.core), (true, true, true));
    // the module loads again: it takes the row and the text is its own
    assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
    assert_eq!(rows_owned_by(&l.core, 1), vec![row]);
    assert_eq!(missing_row(&l.core), (false, false, false));
    l.unload(0);
}

#[test]
fn a_plain_unload_of_a_number_the_map_does_not_hold_frees_the_voice_row_and_leaves_a_gap_row() {
    use dkrt_test_support::contract::locked;
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<MachinesRecipe>>::new(&f);
    forget_numbers_but(&l, &[]);
    // a pinned number is in no map entry
    let pinned = module(0, keys_pinned, sine, 1);
    assert_eq!(l.load(0, &pinned), dkrt_sdk::OK);
    let row = rows_owned_by(&l.core, 1)[0];
    l.unload(0);
    let d = row_table();
    assert_eq!(
        (d.row_owner[row], d.row_type[row]),
        (0, FREE_TYPE),
        "a free row, no placeholder"
    );
    assert_eq!(voice_row_word(&l.core, row, 0), Some(FREE_TYPE));
    assert!(rows_owned_by(&l.core, dkrt_abi::dsp::PLACEHOLDER_OWNER).is_empty());
    // the machine row is the gap row: hidden, no MISSING text, own_dsp 0
    assert_eq!(missing_row(&l.core), (true, false, false));
}

#[test]
fn the_module_of_the_same_number_takes_its_placeholder_row_and_another_module_leaves_it() {
    use dkrt_abi::dsp::PLACEHOLDER_OWNER;
    use dkrt_test_support::contract::locked;
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<MachinesRecipe>>::new(&f);
    assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
    let row = rows_owned_by(&l.core, 1)[0];
    l.core.live_op.set(1);
    l.unload(0);
    // module B (another key) loads: A's placeholder stays, B has its own row
    assert_eq!(l.load(1, &f.b), dkrt_sdk::OK);
    assert_eq!(
        row_table().row_owner[row],
        PLACEHOLDER_OWNER,
        "B did not take A's placeholder"
    );
    assert!(!rows_owned_by(&l.core, 2).contains(&row));
    // A loads again (its number is not refused for the placeholder): it takes its row, and the disabled word is cleared
    assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
    let d = row_table();
    assert_eq!(d.row_owner[row], 1, "A's row is the one it had");
    assert_eq!(
        voice_row_word(&l.core, row, 10),
        Some(0),
        "the disabled word is cleared when the row is published"
    );
    assert_eq!(voice_row_word(&l.core, row, 0), Some(d.row_type[row]));
    // that the row's enable words and what the service holds are those of the first load is the contract suite's case 12b; nothing is left to free at the end
    unsafe { l.driver.live_done(&l.core) };
    assert!(rows_owned_by(&l.core, PLACEHOLDER_OWNER).is_empty());
    l.core.live_op.set(0);
    l.unload(0);
    l.unload(1);
}

#[test]
fn a_failed_publication_into_a_reused_placeholder_row_disables_it_again() {
    use dkrt_abi::dsp::{PLACEHOLDER_OWNER, ROW_STEPS, ROW_WORDS};
    use dkrt_test_support::contract::locked;
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<MachinesRecipe>>::new(&f);
    assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
    let row = rows_owned_by(&l.core, 1)[0];
    let ty = row_table().row_type[row];
    l.core.live_op.set(1);
    l.unload(0);
    // claim the placeholder again (the DSP load of the new version) without publishing
    l.claim_only(0, &f.a);
    let d = row_table();
    assert_eq!(
        (d.row_owner[row], d.row_pub[row]),
        (1, 2),
        "claimed: the DSP holds the disabled placeholder"
    );
    // the steps: word 10 (step ROW_STEPS - 2) carries the mark and the undo that disables the row again; the type write has neither
    let step = |want: u32| {
        let mut w = want;
        unsafe { l.driver.dsp_row_step(&l.core, 0, &mut w, true) }.unwrap()
    };
    let (live, last) = (step(ROW_STEPS - 2), step(ROW_STEPS - 1));
    assert_eq!((live.word % ROW_WORDS, live.value), (10, 0));
    assert!(live.has_undo && live.published.is_some());
    assert_eq!(
        live.undo, ty,
        "the undo of the live step disables the row again"
    );
    assert!(last.last && !last.has_undo && last.published.is_none());
    // a publication that failed after the claim: the teardown parks the row again (a reload) or frees it (not)
    unsafe { l.driver.dsp_clear(&l.core, 0) };
    assert_eq!(
        row_table().row_owner[row],
        PLACEHOLDER_OWNER,
        "parked again"
    );
    unsafe { l.driver.live_done(&l.core) };
    assert_eq!(
        rows_owned_by(&l.core, PLACEHOLDER_OWNER),
        vec![row],
        "the number is in the map: the module is absent and its row stays parked"
    );
}

#[test]
fn a_machine_row_unloaded_in_a_reload_shows_missing_and_plays_no_stock_sound() {
    use dkrt_test_support::contract::locked;
    let _g = locked();
    let f = fixture(DN2.id);
    let l = Lifecycle::<Provided<MachinesRecipe>>::new(&f);
    assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
    l.core.live_op.set(1);
    l.unload(0);
    let s = &reg().s;
    let text = |b: &[u8]| {
        String::from_utf8_lossy(&b[..b.iter().position(|c| *c == 0).unwrap()]).into_owned()
    };
    assert_eq!(
        (text(&s.mach_name[0]), text(&s.mach_short[0])),
        ("MISSING".to_string(), "MISS".to_string())
    );
    let rep = |b: &[u8]| {
        (
            u32::from_be_bytes(b[0..4].try_into().unwrap()),
            text(&b[12..]),
        )
    };
    assert_eq!(
        rep(&s.rep_long[0]),
        (7, "MISSING".to_string()),
        "the descriptor's long name is a firmware string of the text"
    );
    assert_eq!(rep(&s.rep_short[0]), (4, "MISS".to_string()));
    let inf = unsafe { dkrt_svc_rows::rows_info(&l.core) };
    let row = unsafe {
        dkrt_abi::mem::iw(inf, w::M_ROWS)
            + (DYN_TYPE_FIRST - dkrt_abi::mem::iw(inf, w::M_FIRST))
                * dkrt_abi::mem::iw(inf, w::M_ROW_SIZE)
    };
    assert_eq!(
        unsafe { l.core.rd(row + dkrt_abi::mem::iw(inf, w::O_OWN)) },
        1
    );
}
