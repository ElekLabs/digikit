//! The selection's write over a model of the card (`host_io`): the head copies and the tail file, the order that keeps one selection whole through a cut, and what the boot and the C
//! ABI read back.
use super::*;
use crate::fake_platform::test_arena::ScriptedArena;
use crate::host_io::card;
use crate::selection::{BootSelection, OpenDraft, SavedSelection};
use crate::store::TEST_LAYOUT;
use crate::store_tests::{upload, Fixture, L};
use crate::{card as card_gate, store_writer as sw};
use std::collections::BTreeMap;
use std::string::String;
use std::vec::Vec;

fn name(n: usize) -> String {
    std::format!("modules/machine/a-m{n}.dkm")
}

fn names(from: usize, n: usize) -> Vec<String> {
    (from..from + n).map(name).collect()
}

/// A card the runtime owns, and an arena.
fn up() -> (Fixture, ScriptedArena) {
    let f = Fixture::new();
    unsafe { card_gate::check() };
    TEST_LAYOUT.with(|c| c.set(Some(L)));
    (f, ScriptedArena::up())
}

unsafe fn draft_of(paths: &[String]) -> SelectionDraft {
    let mut d = SelectionDraft::begin(0);
    for p in paths {
        d.add(p.as_bytes()).unwrap_or_else(|e| panic!("{p}: {e}"));
    }
    d
}

unsafe fn save(paths: &[String]) -> i32 {
    draft_of(paths).commit(None)
}

/// The two head copies as the card holds them.
fn heads() -> [Option<Record>; 2] {
    let at = |s: u32| card(|c| c.sectors.get(&s).copied()).and_then(|b| sel::decode(&b));
    [at(L.sel_a()), at(L.sel_b())]
}

/// The selection a boot would read: the paths of the saved record, or the status that stopped it.
unsafe fn saved() -> Result<Vec<String>, i32> {
    let d = SelectionDraft::of_saved()?;
    Ok((0..d.count())
        .map(|k| {
            let p = d.path(k).unwrap();
            String::from_utf8_lossy(&p[..p.iter().position(|&c| c == 0).unwrap()]).into_owned()
        })
        .collect())
}

fn writes() -> u32 {
    card(|c| c.writes)
}

type Sectors = BTreeMap<u32, [u8; 512]>;

fn snapshot() -> Sectors {
    card(|c| c.sectors.clone())
}

fn restore(s: &Sectors) {
    card(|c| c.sectors = s.clone());
    crate::store::test_forget_checked();
}

#[test]
fn a_selection_of_eight_or_fewer_writes_the_two_heads_and_no_tail() {
    let _g = up();
    unsafe {
        assert_eq!(save(&names(0, 2)), OK);
        assert_eq!(writes(), 2, "the two copies");
        let [a, b] = heads();
        let (a, b) = (a.unwrap(), b.unwrap());
        assert_eq!((a.count, a.flags, a.tail_ref()), (2, 0, None));
        assert_eq!(a.paths, b.paths);
        assert_eq!(saved(), Ok(names(0, 2)));
        // a full head is still a head
        assert_eq!(save(&names(0, SEL_V1_PATHS)), OK);
        assert_eq!(heads()[0].unwrap().tail_ref(), None);
        assert_eq!(saved(), Ok(names(0, SEL_V1_PATHS)));
    }
}

#[test]
fn a_longer_selection_keeps_its_first_eight_in_the_head_and_the_rest_in_the_tail_file() {
    let _g = up();
    unsafe {
        let long = names(0, SEL_CEIL);
        assert_eq!(save(&long), OK);
        let [a, b] = heads();
        let (a, b) = (a.unwrap(), b.unwrap());
        assert_eq!(
            a.count as usize, SEL_V1_PATHS,
            "the head is a valid v1 record of the first paths"
        );
        assert_eq!(a.tail_ref().unwrap().slot, 0);
        assert_eq!(a.flags, b.flags, "both copies name the same tail");
        assert_eq!(saved(), Ok(long.clone()));
        // the paged calls and the boot read the same selection
        assert_eq!(SavedSelection::count(), SEL_CEIL as i32);
        let mut out = [0u8; SEL_PATH];
        assert_eq!(SavedSelection::path(60, out.as_mut_ptr()), OK);
        assert_eq!(&out[..name(60).len()], name(60).as_bytes());
        assert_eq!(
            SavedSelection::path(SEL_CEIL as u32, out.as_mut_ptr()),
            E_NOT_FOUND
        );
        let boot = BootSelection::load(&a);
        assert_eq!(boot.count(), SEL_CEIL);
        assert_eq!(
            &boot.path(SEL_CEIL - 1).unwrap()[..name(63).len()],
            name(63).as_bytes()
        );
        // the view the boot hands the package: every path, the head's from the record and the rest from the tail, NUL terminated
        let paths = boot.paths();
        assert_eq!(paths.count(), SEL_CEIL);
        for k in [0, SEL_V1_PATHS - 1, SEL_V1_PATHS, 40, SEL_CEIL - 1] {
            let p = paths.path(k).unwrap();
            let got = core::slice::from_raw_parts(p, name(k).len() + 1);
            assert_eq!(got, [name(k).as_bytes(), &[0]].concat(), "path {k}");
        }
        assert!(paths.path(SEL_CEIL).is_none());
        boot.release();
    }
}

/// A card that holds nine paths: the head names eight and the ninth is read from the tail. The boot has a row for every path, so it logs nothing of the count (`SEL_LONG` is for a
/// selection with more paths than rows, or an unreadable tail).
#[test]
fn a_card_with_nine_paths_has_a_row_for_each_and_logs_nothing() {
    let _g = up();
    unsafe {
        assert_eq!(save(&names(0, SEL_V1_PATHS + 1)), OK);
        let head = heads()[0].unwrap();
        assert_eq!(
            head.count as usize, SEL_V1_PATHS,
            "the head holds the first eight"
        );
        let boot = BootSelection::load(&head);
        assert_eq!(
            boot.count(),
            SEL_V1_PATHS + 1,
            "the ninth is read from the tail"
        );
        assert_eq!(
            &boot.path(SEL_V1_PATHS).unwrap()[..name(8).len()],
            name(8).as_bytes()
        );
        // the small ring keeps every event until the first UI frame (`dlog::keeps`): a test before this one may have reached it
        let ui = core::mem::replace(&mut crate::boot::info().ui_reached, 0);
        let before = core::ptr::read_volatile(core::ptr::addr_of!(crate::dlog::DKRT_LOG_COUNT));
        boot.log(dkrt_sdk::BOOT_ROWS);
        crate::boot::info().ui_reached = ui;
        let ring = &*core::ptr::addr_of!(crate::dlog::DKRT_LOG);
        let long: Vec<_> = (0..crate::dlog::RING)
            .map(|i| ring[i])
            .filter(|e| e.seq > before && e.kind == dkrt_sdk::logk::SEL_LONG)
            .collect();
        assert!(
            long.is_empty(),
            "every path has a row: nothing to say about the count"
        );
        boot.release();
    }
}

#[test]
fn the_tail_alternates_between_its_two_slots_and_the_old_slot_stays() {
    let _g = up();
    unsafe {
        assert_eq!(save(&names(0, 10)), OK);
        assert_eq!(heads()[0].unwrap().tail_ref().unwrap().slot, 0);
        assert_eq!(save(&names(20, 12)), OK);
        assert_eq!(heads()[0].unwrap().tail_ref().unwrap().slot, 1);
        assert_eq!(save(&names(40, 9)), OK);
        assert_eq!(heads()[0].unwrap().tail_ref().unwrap().slot, 0);
        assert_eq!(saved(), Ok(names(40, 9)));
        // a selection that fits the head drops the reference; the stale slots stay on the card
        assert_eq!(save(&names(0, 2)), OK);
        let h = heads()[0].unwrap();
        assert_eq!((h.flags, h.count), (0, 2));
        assert!(crate::store_tests::found("digikit/selection.0").size > 0);
        assert!(crate::store_tests::found("digikit/selection.1").size > 0);
    }
}

#[test]
fn a_select_of_two_after_a_long_selection_writes_the_v1_record_bytes() {
    let _g = up();
    unsafe {
        assert_eq!(save(&names(0, 20)), OK);
        let counter = heads()[0].unwrap();
        assert_eq!(save(&names(0, 2)), OK);
        let mut want = Record::empty();
        want.seq = counter.seq + 1;
        want.count = 2;
        want.paths[0][..name(0).len()].copy_from_slice(name(0).as_bytes());
        want.paths[1][..name(1).len()].copy_from_slice(name(1).as_bytes());
        let (mut a, mut b) = ([0u8; 512], [0u8; 512]);
        sel::encode(&want, &mut a);
        card(|c| b = c.sectors[&L.sel_a()]);
        assert_eq!(
            a, b,
            "the sector is the v1 record that a runtime without tails writes"
        );
    }
}

/// The old runtime's `selection_set` of a selection that holds more than the record does is refused, and one that fits drops the tail.
#[test]
fn the_old_calls_see_eight_and_a_flag_and_refuse_a_selection_with_more() {
    let _g = up();
    unsafe {
        assert_eq!(save(&names(0, 12)), OK);
        let mut s: DkrtSelection = core::mem::zeroed();
        assert_eq!(SavedSelection::get(&mut s), OK);
        assert_eq!((s.count, s.flags), (SEL_V1_PATHS as u32, SEL_MORE));
        assert_eq!(&s.paths[7][..name(7).len()], name(7).as_bytes());
        let w = writes();
        assert_eq!(
            SavedSelection::set(&s),
            E_SEL_COUNT,
            "writing it back would drop the rest"
        );
        assert_eq!(writes(), w);
        s.flags = 0;
        assert_eq!(
            SavedSelection::set(&s),
            OK,
            "without the flag it is a selection of eight"
        );
        assert_eq!(saved(), Ok(names(0, 8)));
        // the menu's add appends to the whole selection, tail included
        assert_eq!(save(&names(0, 9)), OK);
        assert_eq!(SavedSelection::add(name(40).as_bytes()), OK);
        assert_eq!(SavedSelection::add(name(40).as_bytes()), OK);
        let mut want = names(0, 9);
        want.push(name(40));
        assert_eq!(saved(), Ok(want));
    }
}

#[test]
fn the_paged_calls_save_a_draft_and_refuse_a_bad_one() {
    let _g = up();
    unsafe {
        assert_eq!(
            OpenDraft::add(b"a/b.dkm\0".as_ptr()),
            E_CONTEXT,
            "no draft is open"
        );
        assert_eq!(OpenDraft::commit(), E_CONTEXT);
        assert_eq!(OpenDraft::begin(0), OK);
        for p in names(0, 11) {
            let z = [p.as_bytes(), b"\0"].concat();
            assert_eq!(OpenDraft::add(z.as_ptr()), OK);
        }
        assert_eq!(
            OpenDraft::add(b"bad path\0".as_ptr()),
            E_SEL_PATH,
            "the draft stays open"
        );
        assert_eq!(OpenDraft::commit(), OK);
        assert_eq!(saved(), Ok(names(0, 11)));
        assert_eq!(OpenDraft::commit(), E_CONTEXT, "committing closes it");
        // a draft that is begun again replaces the open one
        assert_eq!(OpenDraft::begin(0), OK);
        assert_eq!(OpenDraft::begin(sel::FLAG_SAFE_ONCE), OK);
        assert_eq!(OpenDraft::commit(), OK);
        assert_eq!(saved(), Ok(Vec::new()));
        assert_eq!(heads()[0].unwrap().flags, sel::FLAG_SAFE_ONCE);
    }
}

#[test]
fn a_store_error_writes_no_head() {
    let _g = up();
    unsafe {
        assert_eq!(save(&names(0, 2)), OK);
        let heads_before = snapshot();
        // the store refuses every card write after the first: the tail's data goes in, its commit does not
        core::ptr::write_volatile(core::ptr::addr_of_mut!(sw::DKRT_UPLOAD_CUT), 1);
        core::ptr::write_volatile(core::ptr::addr_of_mut!(sw::DKRT_UPLOAD_WRITES), 0);
        let r = save(&names(0, 12));
        core::ptr::write_volatile(core::ptr::addr_of_mut!(sw::DKRT_UPLOAD_CUT), 0);
        assert!(r == E_SEL_WRITE, "the write failed: {r}");
        let copies = |s: &Sectors| (s.get(&L.sel_a()).copied(), s.get(&L.sel_b()).copied());
        assert_eq!(
            copies(&snapshot()),
            copies(&heads_before),
            "the heads are as they were"
        );
        assert_eq!(saved(), Ok(names(0, 2)));
    }
}

/// The status says what the card holds: a save whose first head landed is saved, whatever the second copy did.
#[test]
fn a_save_is_refused_only_when_the_new_selection_is_not_current() {
    let _g = up();
    unsafe {
        assert_eq!(save(&names(0, 2)), OK);
        let first = first_write(&current());
        let at = |i: u32| if i == 0 { L.sel_a() } else { L.sel_b() };
        card(|c| c.bad_writes = std::vec![at(1 - first)]);
        assert_eq!(save(&names(0, 3)), OK, "the first copy landed");
        assert_eq!(saved(), Ok(names(0, 3)));
        let first = first_write(&current());
        card(|c| c.bad_writes = std::vec![at(first)]);
        assert_eq!(save(&names(0, 4)), E_SEL_WRITE, "no copy landed");
        assert_eq!(saved(), Ok(names(0, 3)));
        card(|c| c.bad_writes.clear());
    }
}

#[test]
fn a_selection_that_cannot_be_read_writes_nothing() {
    let _g = up();
    unsafe {
        assert_eq!(save(&names(0, 12)), OK);
        let w = writes();
        card(|c| c.bad_reads = std::vec![L.sel_a(), L.sel_b()]);
        assert_eq!(save(&names(0, 2)), E_READ);
        assert_eq!(writes(), w);
        card(|c| c.bad_reads.clear());
    }
}

/// What a boot would use after a cut: the saved selection, whole, or the status of its tail.
unsafe fn boot_paths() -> Result<Vec<String>, i32> {
    saved()
}

/// A cut after each step of a write, from each state the card can be in: the selection is the old one, whole, or the new one, whole.
#[test]
fn a_cut_after_any_step_leaves_the_old_or_the_new_selection_whole() {
    let _g = up();
    unsafe {
        let new = names(30, 14);
        // (the way to the prior state, what it holds)
        let priors: [(&str, Vec<Vec<String>>, Vec<String>); 5] = [
            ("none", Vec::new(), Vec::new()),
            ("v1", std::vec![names(0, 2)], names(0, 2)),
            ("v2 in slot 0", std::vec![names(0, 10)], names(0, 10)),
            (
                "v2 in slot 1",
                std::vec![names(0, 10), names(10, 11)],
                names(10, 11),
            ),
            ("one copy bad", std::vec![names(0, 12)], names(0, 12)),
        ];
        for (what, steps, old) in priors {
            restore(&Sectors::new());
            card_gate::check();
            for s in &steps {
                assert_eq!(save(s), OK, "{what}");
            }
            if what == "one copy bad" {
                card(|c| c.sectors.insert(L.sel_b(), [0u8; 512]));
            }
            let base = snapshot();
            // step 1 only: the tail
            let mut d = draft_of(&new);
            let cur = match current() {
                Choice::Use { record, .. } => record,
                _ => Record::empty(),
            };
            let tail = d.write_tail(&cur);
            assert!(matches!(tail, Ok(Some(_))), "{what}: {tail:?}");
            assert_eq!(
                boot_paths(),
                Ok(old.clone()),
                "{what}: after the tail alone"
            );
            // steps 1 and 2: the tail and the first head (`SELECT_ONE` of that copy)
            restore(&base);
            let first = first_write(&current());
            assert_eq!(draft_of(&new).commit(Some(first)), OK);
            let got = boot_paths();
            assert!(
                got == Ok(old.clone()) || got == Ok(new.clone()),
                "{what}: after the first head: {got:?}"
            );
            // all three
            restore(&base);
            assert_eq!(draft_of(&new).commit(None), OK);
            assert_eq!(boot_paths(), Ok(new.clone()), "{what}: all steps");
        }
    }
}

#[test]
fn a_tail_that_is_not_the_one_the_head_names_loads_the_first_eight_and_says_why() {
    let _g = up();
    unsafe {
        assert_eq!(save(&names(0, 12)), OK);
        let head = heads()[0].unwrap();
        // another file in the slot: a tail for another head
        let mut other = std::vec![0u8; dkrt_sdk::sel_tail::Tail::bytes(1)];
        let mut p = [0u8; SEL_PATH];
        p[..4].copy_from_slice(b"x/y\0");
        dkrt_sdk::sel_tail::Tail::encode(&[p], 0, &mut other);
        assert_eq!(upload("digikit/selection.0", &other), OK);
        let boot = BootSelection::load(&head);
        assert_eq!(
            boot.count(),
            SEL_V1_PATHS,
            "the boot loads what the head holds"
        );
        boot.release();
        assert_eq!(saved(), Err(E_READ));
        assert_eq!(SavedSelection::count(), E_READ);
    }
}

#[test]
fn a_selection_saved_while_a_restart_is_marked_keeps_the_mark() {
    let _g = up();
    unsafe {
        assert_eq!(save(&names(0, 2)), OK);
        assert_eq!(
            crate::restart_note::leave(crate::restart_note::REASON_HOST),
            OK
        );
        // the card settle of the restart lets tasks run: the menu saves a selection now
        assert_eq!(save(&names(0, 3)), OK);
        assert_eq!(saved().unwrap().len(), 3);
        for h in heads().into_iter().flatten() {
            assert_eq!(
                h.restart_reason(),
                crate::restart_note::REASON_HOST,
                "seq {}",
                h.seq
            );
        }
        // a long selection (a tail) keeps it too
        assert_eq!(save(&names(0, 12)), OK);
        assert_eq!(
            heads()
                .into_iter()
                .flatten()
                .map(|h| h.restart_reason())
                .max(),
            Some(crate::restart_note::REASON_HOST)
        );
    }
}
