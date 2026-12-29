//! The cases at the seam: what the user sees across a save, a load and a restart, with both owners real.
use crate::files::{file_bytes, path};
use crate::rig::Rig;
use crate::seam::World;
use dkrt_sdk::logk;
use dkrt_svc_project::dkp;
use dkrt_test_support::contract::locked;
use dkrt_test_support::ServiceCall;

const SLOT: u32 = 12;
const NAME: &[u8] = b"SONG";
const STAMP: u32 = 0x77;
const TAG: u8 = 3;

/// A card with a saved project in `SLOT`, and a device that has loaded it.
fn card_with_project() -> Rig {
    let mut r = Rig::new();
    r.rec(SLOT, NAME, STAMP);
    r.f().store.insert(
        path(SLOT, NAME),
        file_bytes(SLOT as u8, NAME, STAMP, 1, &[]),
    );
    r
}

impl World {
    /// The user loads the project in `SLOT`: the stock setter's hook, and the firmware decodes the kits.
    fn load_project(&self) {
        self.seam.rig.borrow_mut().hook_slot(SLOT);
        self.firmware_decode();
        self.settle();
    }

    fn save_project(&self) {
        self.seam.rig.borrow_mut().hook_save(SLOT);
        self.settle();
    }

    fn stored_part(&self) -> Vec<u8> {
        let r = self.seam.rig.borrow();
        dkp::part(&r.fr().store[&path(SLOT, NAME)], TAG).to_vec()
    }
}

#[test]
fn values_saved_in_two_kits_come_back_after_a_plain_load() {
    let _g = locked();
    let w = World::start(card_with_project());
    w.ui_pass();
    w.load_project();
    w.effect(0, &w.f.a2);
    w.set(5, 0, 0, 0x1234);
    w.set(77, 0, 0, 0x0456);
    w.save_project();
    assert!(!w.stored_part().is_empty(), "the file holds the part");
    w.set(5, 0, 0, 0x2222);
    w.set(77, 0, 0, 0x3333);
    w.load_project();
    assert_eq!(w.word(5, 0, 0), 0x1234);
    assert_eq!(w.word(77, 0, 0), 0x0456);
    w.unload(0);
}

/// The user saves and loads again, with the kits made in the order `decode` says relative to the setter's hook.
fn save_then_load(card: Rig, decode: impl Fn(&World)) -> World {
    let w = World::start(card);
    w.ui_pass();
    w.seam.rig.borrow_mut().hook_slot(SLOT);
    w.firmware_decode();
    w.settle();
    w.effect(0, &w.f.a2);
    w.set(5, 0, 0, 0x1234);
    w.set(77, 0, 0, 0x0456);
    w.save_project();
    w.set(5, 0, 0, 0x2222);
    w.set(77, 0, 0, 0x3333);
    decode(&w);
    w
}

fn kept(w: &World) -> (i32, i32) {
    (w.word(5, 0, 0), w.word(77, 0, 0))
}

#[test]
fn the_first_save_of_a_project_with_no_file_writes_the_part() {
    let _g = locked();
    let mut card = Rig::new();
    card.rec(SLOT, NAME, STAMP);
    let w = save_then_load(card, |w| w.load_project());
    assert_eq!(kept(&w), (0x1234, 0x0456));
    w.unload(0);
}

#[test]
fn the_setter_before_the_decode_and_a_decode_the_passes_interrupt() {
    let _g = locked();
    // the setter first, the kits made while the project service reads the file
    let w = save_then_load(card_with_project(), |w| {
        w.seam.rig.borrow_mut().hook_slot(SLOT);
        w.ui_pass();
        w.firmware_kits(0, 60);
        w.ui_pass();
        w.firmware_kits(60, 129);
        w.settle();
    });
    assert_eq!(kept(&w), (0x1234, 0x0456));
    w.unload(0);
}

#[test]
fn a_decode_that_comes_after_the_install_is_given_the_saved_values_by_the_marks() {
    let _g = locked();
    let w = save_then_load(card_with_project(), |w| {
        w.seam.rig.borrow_mut().hook_slot(SLOT);
        w.settle();
        w.firmware_decode();
        w.settle();
    });
    assert_eq!(kept(&w), (0x1234, 0x0456));
    w.unload(0);
}

#[test]
fn a_load_right_after_the_save_before_the_file_is_written() {
    let _g = locked();
    let w = save_then_load(card_with_project(), |_| {});
    // the second round: save, then load without a pass between
    w.set(5, 0, 0, 0x4321);
    w.seam.rig.borrow_mut().hook_save(SLOT);
    // the part is brought up to date in the second pass; the write is not done yet
    w.ui_pass();
    w.ui_pass();
    assert!(w.seam.rig.borrow().p.busy());
    w.seam.rig.borrow_mut().hook_slot(SLOT);
    w.firmware_decode();
    w.settle();
    assert_eq!(w.word(5, 0, 0), 0x4321, "the load follows the save");
    w.unload(0);
}

#[test]
fn a_boot_finds_the_saved_values_whether_the_effect_comes_before_or_after_the_project() {
    let _g = locked();
    for effect_first in [false, true] {
        let w = save_then_load(card_with_project(), |_| {}).restart(false);
        w.ui_pass();
        if effect_first {
            w.effect(0, &w.f.a2);
        }
        // the firmware decodes the project and calls the setter
        w.load_project();
        if !effect_first {
            w.effect(0, &w.f.a2);
            w.settle();
        }
        assert_eq!(kept(&w), (0x1234, 0x0456), "effect first: {effect_first}");
        w.unload(0);
    }
}

#[test]
fn a_live_bring_up_binds_the_current_project_and_finds_the_saved_values() {
    let _g = locked();
    let w = save_then_load(card_with_project(), |_| {}).restart(true);
    w.firmware_decode();
    w.effect(0, &w.f.a2);
    w.settle();
    assert_eq!(kept(&w), (0x1234, 0x0456));
    w.unload(0);
}

const LIVE: u32 = 0x4d;

/// The stamps as the device makes them: every load gives the project a new live stamp, which the setter's hook sees; the save gives the slot's record the live stamp, `refresh` says
/// whether the record shows it before the next load.
fn stamped_round(refresh_before_load: bool) -> World {
    let w = World::start(card_with_project());
    w.ui_pass();
    w.seam.rig.borrow_mut().live(NAME, LIVE);
    w.seam.rig.borrow_mut().hook_slot(SLOT);
    w.firmware_decode();
    w.settle();
    w.effect(0, &w.f.a2);
    w.set(5, 0, 0, 0x1234);
    w.save_project();
    if refresh_before_load {
        w.seam.rig.borrow_mut().rec(SLOT, NAME, LIVE);
    }
    w.set(5, 0, 0, 0x2222);
    w.seam.rig.borrow_mut().live(NAME, LIVE + 1);
    w.load_project();
    w
}

#[test]
fn with_the_live_stamp_a_load_after_the_slots_record_is_refreshed_finds_the_values() {
    let _g = locked();
    let w = stamped_round(true);
    assert_eq!(w.word(5, 0, 0), 0x1234);
    w.unload(0);
}

#[test]
fn with_the_live_stamp_a_load_before_the_slots_record_is_refreshed() {
    let _g = locked();
    let w = stamped_round(false);
    assert_eq!(w.word(5, 0, 0), 0x1234);
    w.unload(0);
}

#[test]
fn the_effects_module_reloaded_while_a_project_loads_finds_the_saved_values() {
    let _g = locked();
    // when the unload and the new load come, relative to the install of the project: before it, between the decode and the install, after it
    for (unload_at, load_at) in [(0, 1), (0, 5), (3, 6), (7, 8)] {
        let w = save_then_load(card_with_project(), |_| {});
        w.seam.rig.borrow_mut().hook_slot(SLOT);
        w.firmware_decode();
        for step in 0..12 {
            if step == unload_at {
                w.unload(0);
            }
            if step == load_at {
                w.effect(0, &w.f.a2);
            }
            w.ui_pass();
        }
        w.settle();
        assert_eq!(
            kept(&w),
            (0x1234, 0x0456),
            "unload at {unload_at}, load at {load_at}"
        );
        w.unload(0);
    }
}

/// A project that is in no slot: the live mirror has its record, no slot does.
fn unsaved_project() -> World {
    let mut card = Rig::new();
    card.live(NAME, STAMP);
    // the service starts over the card: it reads the firmware's pair, a project in no slot
    card.restart();
    let w = World::start(card);
    w.ui_pass();
    w.firmware_decode();
    w.settle();
    w.effect(0, &w.f.a2);
    w
}

impl World {
    /// The first save of the live project: the stock save gives `SLOT` the live name and stamp, calls the setter, then saves.
    fn first_save(&self) {
        {
            let mut r = self.seam.rig.borrow_mut();
            r.rec(SLOT, NAME, STAMP);
            r.hook_slot(SLOT);
            r.hook_save(SLOT);
        }
        self.settle();
    }

    fn turn(&self, values: (i32, i32)) {
        self.set(5, 0, 0, values.0);
        self.set(77, 0, 0, values.1);
    }
}

/// The user turns knobs in a project that was never saved and saves it: stock calls the setter with the new slot, then saves. The values are the user's: they stay in the kits and are
/// in the file.
#[test]
fn the_first_save_of_a_project_that_is_in_no_slot_keeps_the_values() {
    let _g = locked();
    let w = unsaved_project();
    w.turn((0x1234, 0x0456));
    w.first_save();
    assert_eq!(kept(&w), (0x1234, 0x0456), "the save changes no knob");
    assert!(!w.stored_part().is_empty(), "the file holds the part");
    w.turn((0x2222, 0x3333));
    w.load_project();
    assert_eq!(kept(&w), (0x1234, 0x0456), "the file has the values");
    w.unload(0);
}

#[test]
fn a_new_project_turned_and_saved_for_the_first_time_keeps_the_values() {
    let _g = locked();
    let w = World::start(card_with_project());
    w.ui_pass();
    w.load_project();
    w.effect(0, &w.f.a2);
    w.turn((0x0111, 0x0222));
    w.settle();
    // New: another live stamp, the setter's -1, the kits made again
    {
        let mut r = w.seam.rig.borrow_mut();
        r.live(b"NEW", LIVE);
        r.hook_slot(u32::MAX);
    }
    w.firmware_decode();
    w.settle();
    w.turn((0x1234, 0x0456));
    {
        let mut r = w.seam.rig.borrow_mut();
        r.rec(SLOT + 1, b"NEW", LIVE);
        r.hook_slot(SLOT + 1);
        r.hook_save(SLOT + 1);
    }
    w.settle();
    assert_eq!(kept(&w), (0x1234, 0x0456), "the save changes no knob");
    w.turn((0x2222, 0x3333));
    w.seam.rig.borrow_mut().hook_slot(SLOT + 1);
    w.firmware_decode();
    w.settle();
    // the same pair as the open one is no load: the load of the card gives a new live stamp
    w.seam.rig.borrow_mut().live(b"NEW", LIVE + 1);
    w.seam.rig.borrow_mut().hook_slot(SLOT + 1);
    w.firmware_decode();
    w.settle();
    assert_eq!(kept(&w), (0x1234, 0x0456), "the file has the values");
    w.unload(0);
}

#[test]
fn a_load_of_another_project_after_the_first_save_and_back_gives_each_its_values() {
    let _g = locked();
    let w = unsaved_project();
    w.turn((0x1234, 0x0456));
    w.first_save();
    // the other project, in SLOT + 1, has no digikit values: its kits have the effect's defaults
    {
        let mut r = w.seam.rig.borrow_mut();
        r.rec(SLOT + 1, b"OTHER", LIVE);
        r.live(b"OTHER", LIVE + 1);
        r.hook_slot(SLOT + 1);
    }
    w.firmware_decode();
    w.settle();
    assert_ne!(kept(&w), (0x1234, 0x0456), "the other project's kits");
    w.seam.rig.borrow_mut().live(NAME, LIVE + 2);
    w.load_project();
    assert_eq!(kept(&w), (0x1234, 0x0456));
    w.unload(0);
}

/// Project `NAME` in `SLOT`, saved once with `OLD` and turned to `NEW` since; its slot's record shows the live stamp.
fn saved_then_turned() -> World {
    let w = World::start(card_with_project());
    w.ui_pass();
    w.seam.rig.borrow_mut().live(NAME, LIVE);
    w.seam.rig.borrow_mut().hook_slot(SLOT);
    w.firmware_decode();
    w.settle();
    w.effect(0, &w.f.a2);
    w.turn(OLD);
    w.save_project();
    w.seam.rig.borrow_mut().rec(SLOT, NAME, LIVE);
    w.turn(NEW);
    w
}

const OLD: (i32, i32) = (0x1234, 0x0456);
const NEW: (i32, i32) = (0x2222, 0x3333);

impl World {
    /// Stock makes the kits of the project in `SLOT + 1` and names it: the rest of a "save before loading".
    fn stock_loads_the_other(&self) {
        {
            let mut r = self.seam.rig.borrow_mut();
            r.rec(SLOT + 1, b"OTHER", LIVE + 9);
            r.live(b"OTHER", LIVE + 1);
        }
        self.firmware_decode();
        self.seam.rig.borrow_mut().hook_slot(SLOT + 1);
        self.settle();
    }

    /// The values of the project in `SLOT` when it is loaded again.
    fn load_it_again(&self) -> (i32, i32) {
        self.seam.rig.borrow_mut().live(NAME, LIVE + 2);
        self.load_project();
        kept(self)
    }
}

#[test]
fn a_load_that_comes_before_any_pass_after_the_save_keeps_the_saved_values_and_says_so() {
    let _g = locked();
    let w = saved_then_turned();
    w.seam.rig.borrow_mut().hook_save(SLOT);
    w.stock_loads_the_other();
    assert_eq!(not_saved(&w), 1, "the user is told");
    assert_eq!(w.load_it_again(), OLD, "never the other project's values");
    w.unload(0);
}

#[test]
fn a_load_while_the_store_is_busy_leaves_the_saved_project_its_values() {
    let _g = locked();
    let w = saved_then_turned();
    {
        let mut r = w.seam.rig.borrow_mut();
        r.f().refuse_list = 3;
        r.hook_save(SLOT);
    }
    for _ in 0..6 {
        w.ui_pass();
    }
    w.seam.rig.borrow_mut().live(b"OTHER", LIVE + 1);
    w.firmware_decode();
    w.seam.rig.borrow_mut().hook_slot(SLOT + 1);
    for _ in 0..8 {
        w.seam.rig.borrow_mut().f().now += 2000;
        w.settle();
    }
    assert_eq!(not_saved(&w), 0);
    assert_eq!(w.load_it_again(), NEW);
    w.unload(0);
}

/// The `FX_PART` logs that say a save could not take the kits' values (reason 5).
fn not_saved(w: &World) -> usize {
    w.l.core
        .calls()
        .iter()
        .filter(|c| matches!(c, ServiceCall::Log { kind, args, .. } if *kind == logk::FX_PART && args[0] == 5))
        .count()
}

#[test]
fn a_kit_the_firmware_makes_while_the_effect_is_parked_gets_the_effects_defaults() {
    let _g = locked();
    let w = unsaved_project();
    let default = w.word(5, 0, 0);
    w.turn((0x1234, 0x0456));
    w.unload(0);
    w.ui_pass();
    // a kit clear: stock's init, then the init hook
    w.cleared_kit(5);
    w.first_save();
    w.effect(0, &w.f.a2);
    w.settle();
    w.seam.rig.borrow_mut().live(NAME, LIVE);
    w.load_project();
    assert_eq!(
        kept(&w),
        (default, 0x0456),
        "kit 5 was cleared, kit 77 keeps its value"
    );
    w.unload(0);
}

#[test]
fn a_load_forgets_a_parked_effect_and_the_kit_hooks_no_longer_give_its_defaults() {
    let _g = locked();
    let w = World::start(card_with_project());
    w.ui_pass();
    w.load_project();
    w.effect(0, &w.f.a2);
    w.unload(0);
    w.seam.rig.borrow_mut().live(NAME, LIVE);
    w.load_project();
    w.cleared_kit(5);
    assert_eq!(w.word(5, 0, 0), 0x7000, "stock's own word stays");
}

impl World {
    /// The entry of the stock save of `slot`, and its exit.
    fn save_starts(&self, slot: u32) {
        self.seam.rig.borrow_mut().hook_start(slot);
    }

    fn save_ends(&self, slot: u32) {
        self.seam.rig.borrow_mut().hook_exit(slot);
    }
}

#[test]
fn one_pass_during_a_save_is_enough_for_the_load_that_follows_it() {
    let _g = locked();
    let w = saved_then_turned();
    w.save_starts(SLOT);
    w.ui_pass();
    w.ui_pass();
    w.save_ends(SLOT);
    w.stock_loads_the_other();
    assert_eq!(not_saved(&w), 0);
    assert_eq!(w.load_it_again(), NEW);
    w.unload(0);
}

#[test]
fn an_edit_during_the_save_is_not_in_the_file_which_has_the_values_of_its_start() {
    let _g = locked();
    let w = saved_then_turned();
    w.save_starts(SLOT);
    w.settle();
    w.turn((0x0111, 0x0222));
    w.save_ends(SLOT);
    w.settle();
    assert_eq!(w.load_it_again(), NEW);
    w.unload(0);
}

#[test]
fn a_save_that_fails_writes_nothing_and_leaves_the_live_values() {
    let _g = locked();
    let w = saved_then_turned();
    w.save_starts(SLOT);
    w.settle();
    assert_eq!(kept(&w), NEW);
    // no exit hook: stock's write failed
    assert_eq!(
        w.load_it_again(),
        OLD,
        "the file is the one of the save before"
    );
    w.unload(0);
}

#[test]
fn of_two_saves_in_a_row_the_file_has_the_second() {
    let _g = locked();
    let w = saved_then_turned();
    for values in [NEW, (0x0111, 0x0222)] {
        w.turn(values);
        w.save_starts(SLOT);
        w.settle();
        w.save_ends(SLOT);
        w.settle();
    }
    w.turn(OLD);
    assert_eq!(w.load_it_again(), (0x0111, 0x0222));
    w.unload(0);
}

/// A load saves the mirror (slot 0x80) after it has set the new stamp: noting it would ask the part for the loaded kits.
#[test]
fn the_mirror_save_of_a_load_asks_nothing() {
    let _g = locked();
    let w = saved_then_turned();
    w.seam.rig.borrow_mut().live(b"OTHER", LIVE + 1);
    w.firmware_decode();
    w.save_starts(0x80);
    w.seam.rig.borrow_mut().hook_slot(SLOT + 1);
    w.settle();
    assert_eq!(w.load_it_again(), OLD);
    w.unload(0);
}

/// Project B lists `b/x`, which wants the one send cell that the loaded effect `a/y` must leave, and is loaded while the sequencer plays: at stop the runtime's move goes first,
/// and the restore loads `b/x` into the cell it left.
#[test]
fn a_restore_waits_for_the_move_of_a_loaded_effect() {
    use crate::fixture::{dyn_fx_gain_b_send, facts, fx_alt, keys_a, keys_b, module, KIT_CELL};
    let _g = locked();
    let mut r = Rig::new();
    r.rec(SLOT, NAME, STAMP);
    let mut image = Box::new(dkp::Image::new());
    dkp::reset(&mut image.0, crate::DEV, SLOT as u8, &crate::n16(NAME), STAMP);
    dkp::set_modules(&mut image.0, dkp::Room::whole(), &[(b"b/x", 1)]).unwrap();
    dkp::seal(&mut image.0, 1);
    let used = dkp::head_of(&image.0).used as usize;
    r.f().store.insert(path(SLOT, NAME), image.0[..used].to_vec());
    r.f().card("fx", "b/x");
    let w = World::start(r);
    // one send cell
    // SAFETY: the fake core's image
    unsafe {
        assert_eq!(
            dkrt_svc_fx::image::PageTable.bind_facts(&w.l.core, &facts(KIT_CELL, 1, 13)),
            0
        );
    }
    w.l.core.load_module(1, b"a/y");
    w.l.core.load_module(2, b"b/x");
    let y = module(0, keys_a, fx_alt, 2);
    let x = module(1, keys_b, dyn_fx_gain_b_send, 3);
    w.ui_pass();
    w.effect(0, &y);
    // the sequencer plays; project B: `y` on the master, `x` on the send bus
    w.seam.rig.borrow_mut().f().playing = true;
    *w.l.core.project.borrow_mut() = Some(vec![(b"~fx/route/a/y".to_vec(), vec![0])]);
    w.seam.rig.borrow_mut().hook_slot(SLOT);
    w.firmware_decode();
    for _ in 0..30 {
        w.ui_pass();
        if w.l.core.live_job.get()[0] == 1 {
            w.l.core
                .live_job
                .set([2, dkrt_sdk::E_RELOAD_PLAYING as u32, 0, 0, 3]);
            // the runtime holds the move from here on
            w.seam.rig.borrow_mut().f().changes_pending = true;
        }
    }
    assert!(
        !w.l.core.reload_when_possible.borrow().is_empty(),
        "y's move waits"
    );
    // the stop: the restore asks for nothing while the move is held
    w.seam.rig.borrow_mut().f().playing = false;
    for _ in 0..50 {
        w.seam.rig.borrow_mut().f().now += 2000;
        w.ui_pass();
    }
    assert_eq!(w.seam.rig.borrow_mut().f().live_asked, 0);
    // the runtime's reload of `y`, then `x`'s restore
    w.l.unload(0);
    assert_eq!(w.l.load(0, &y), 0);
    w.seam.rig.borrow_mut().f().hold_jobs = true;
    w.seam.rig.borrow_mut().f().changes_pending = false;
    for _ in 0..5 {
        w.seam.rig.borrow_mut().f().now += 2000;
        w.ui_pass();
    }
    assert_eq!(w.seam.rig.borrow_mut().f().live_asked, 1);
    assert_eq!(w.l.load(1, &x), 0, "`y` has left the cell");
    w.l.unload(1);
    w.l.unload(0);
}
