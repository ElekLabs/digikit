//! The send amounts of each kit: the seam between the Sound words of the kits, fx's part of the project and the stock loaders, over a fake of the project service
//! (`fixture::project`). One test for each row of the tables of docs/design/digikit-project.md section 9 ("Send amounts for each kit") that a host can show.
mod fixture;
use core::ptr::{addr_of, addr_of_mut, write_volatile};
use core::sync::atomic::Ordering;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::dsp::{FXW_AMT0, FX_ROW_WORDS, WIN_FX};
use dkrt_abi::mem::FwMem;
use dkrt_svc_fx::image;
use dkrt_svc_fx::project_part::{BEFORE_FREEZE, INSTALLED};
use dkrt_svc_fx::route_menu::HOST_TOASTS;
use dkrt_test_support::contract::{locked, Fixture};
use dkrt_test_support::{FakeCore, ServiceCall};
#[allow(unused_imports)]
pub use fixture::file::{builder, DK_SVC_OWNER};
use fixture::probe::*;
use fixture::project::*;
use fixture::*;

/// The device-wide amount of the effect, track by track, where a test sets one.
const DEVICE: u8 = 7;
/// The kit of the pattern that is current.
const LIVE: u32 = 0;
/// The `reason` of a save that found loaded kits.
const LOADED_SINCE: u32 = 5;

fn send_at(kit: u32, track: u32) -> u32 {
    DATA + KIT_BASE + kit * STRIDE + SOUND_OFF + SOUND_STRIDE * track + 0x14 + 2 * SEND_INDEX[0]
}

fn amount(core: &FakeCore, kit: u32, track: u32) -> i32 {
    unsafe { core.rd16(send_at(kit, track)) >> 8 }
}

fn turn(core: &FakeCore, kit: u32, track: u32, to: u8) {
    unsafe { core.wr16(send_at(kit, track), i32::from(to) << 8) }
}

/// The stock initialiser or a stock load: the words of the kit are zero.
fn zero_kit(core: &FakeCore, kit: u32) {
    for t in 0..16 {
        turn(core, kit, t, 0);
    }
}

fn zero_all(core: &FakeCore) {
    for k in 0..=128 {
        zero_kit(core, k);
    }
}

/// The counters that the stock paths' hooks move.
fn stock_built() {
    // SAFETY: the test holds the lock of the suite
    unsafe {
        let at = addr_of_mut!(image::DKRT_FXP_NINIT);
        write_volatile(at, *at + 1);
    }
}

/// The stock sound loader ran (a preset load, a track's reload, or a kit file read for the Load Kit list): 16 counts.
fn sound_load(core: &FakeCore) {
    // SAFETY: as above
    unsafe {
        // the sound loader's count, which fx reads through the bound table
        let at = DevAddr::of_static(addr_of!(image::DKRT_FXP_NSOUND)).get();
        core.wr(at, core.rd(at) + 16);
    }
}

/// A kit from the +Drive or SysEx replaces the live kit: the stock copy, then the hook's mark of that kit.
fn kit_assigned(core: &FakeCore) {
    zero_kit(core, LIVE);
    copied_to(LIVE as usize);
}

fn passes(r: &Run, n: usize) {
    for _ in 0..n {
        pass(&r.l);
    }
}

fn set_device_amounts(core: &FakeCore) {
    core.settings
        .borrow_mut()
        .push((b"fx/send/fake".to_vec(), vec![DEVICE; 16]));
}

/// A run with the send effect placed (cell 0) over `project`, its values worked off.
fn placed(f: &'static Fixture, project: &'static FakeProject, device: bool) -> Run {
    let r = run_with(f, project);
    if device {
        set_device_amounts(&r.l.core);
    }
    pass(&r.l);
    assert_eq!(r.l.load(0, &r.f.a2), dkrt_sdk::OK);
    assert_eq!(sends_used(&r.l), 1);
    pass(&r.l);
    r
}

fn settings_writes(core: &FakeCore) -> usize {
    core.calls()
        .iter()
        .filter(|c| matches!(c, ServiceCall::SettingsPut(..)))
        .count()
}

/// The entries of a part: key, listed kits, defaults.
fn entries(part: &[u8]) -> Vec<(u32, usize, [u16; 8], Vec<u8>)> {
    let mut out = Vec::new();
    let mut at = 1;
    while at < part.len() {
        let start = at;
        let key = u32::from_be_bytes(part[at..at + 4].try_into().unwrap());
        let n = usize::from(part[at + 5]);
        let defaults = core::array::from_fn(|w| {
            u16::from_be_bytes([part[at + 6 + 2 * w], part[at + 7 + 2 * w]])
        });
        at += 22;
        for _ in 0..n {
            at += 2 + 2 * part[at + 1].count_ones() as usize;
        }
        out.push((key, n, defaults, part[start..at].to_vec()));
    }
    out
}

/// A project with `value` sent by track 2 of kit 1, as a save leaves it.
fn saved_project(f: &'static Fixture, value: u8) -> Vec<u8> {
    let r = placed(f, FakeProject::new(), false);
    turn(&r.l.core, 1, 2, value);
    r.tell(BEFORE_FREEZE);
    let part = r.project.bytes_now();
    r.l.unload(0);
    part
}

/// A turn changes the live kit only, reaches the DSP, and writes no setting. An idle pass writes nothing to the link.
#[test]
fn a_turn_changes_the_live_kit_and_the_dsp_and_nothing_else() {
    let _g = locked();
    let r = placed(fixture_with_project(), FakeProject::new(), false);
    turn(&r.l.core, LIVE, 3, 40);
    passes(&r, 3);
    assert_eq!(amount(&r.l.core, 1, 3), 0, "no other kit");
    assert_eq!(settings_writes(&r.l.core), 0);
    let sets = || -> Vec<u32> {
        r.l.core
            .calls()
            .iter()
            .filter_map(|c| match c {
                ServiceCall::Set { slot, value } => (u32::from(slot.win) == WIN_FX
                    && slot.word == FX_ROW_WORDS * 6 + FXW_AMT0)
                    .then_some(*value),
                _ => None,
            })
            .collect()
    };
    assert_eq!(sets(), [40 << 24], "the DSP row gets the live kit's");
    passes(&r, 3);
    assert_eq!(sets().len(), 1);
    r.l.unload(0);
}

/// Two kits with different amounts: a save keeps both, a load of another project gives its own, and the load of the saved one brings both back. The entry's defaults are what most
/// kits have, so only the kits that differ take a line.
#[test]
fn the_amounts_of_each_kit_are_saved_and_come_back() {
    let _g = locked();
    let r = placed(fixture_with_project(), FakeProject::new(), true);
    assert_eq!(amount(&r.l.core, 9, 5), i32::from(DEVICE), "no entry yet");
    turn(&r.l.core, 0, 3, 40);
    turn(&r.l.core, 5, 3, 90);
    r.tell(BEFORE_FREEZE);
    let saved = r.project.bytes_now();
    let send = entries(&saved)
        .into_iter()
        .find(|e| e.2 == [0x0707; 8])
        .expect("the entry of the amounts");
    assert_eq!(send.1, 2, "the two kits that differ");
    r.project.set(&[]);
    r.tell(INSTALLED);
    assert_eq!(amount(&r.l.core, 5, 3), i32::from(DEVICE));
    r.project.set(&saved);
    r.tell(INSTALLED);
    assert_eq!(amount(&r.l.core, 0, 3), 40);
    assert_eq!(amount(&r.l.core, 5, 3), 90);
    assert_eq!(amount(&r.l.core, 5, 4), i32::from(DEVICE));
    assert_eq!(settings_writes(&r.l.core), 0);
    r.l.unload(0);
}

/// Kit reload, temporary pattern reload: the loader zeroed the kit, the pass gives it its saved amounts, and the live kit's put-back does not undo that.
#[test]
fn a_reloaded_kit_gets_its_saved_amounts() {
    let _g = locked();
    let r = placed(fixture_with_project(), FakeProject::new(), true);
    turn(&r.l.core, LIVE, 2, 50);
    r.tell(BEFORE_FREEZE);
    turn(&r.l.core, LIVE, 2, 60);
    passes(&r, 2);
    zero_kit(&r.l.core, LIVE);
    sound_load(&r.l.core);
    loader_ran_on(LIVE as usize);
    passes(&r, 8);
    assert_eq!(amount(&r.l.core, LIVE, 2), 50);
    r.l.unload(0);
}

/// A clear of a kit and then a load of project B: B's amounts, not A's. The load runs over passes before `installed`, with A's part still in the image; no pass writes the part
/// without a save, and a save asked in such a pass is refused.
#[test]
fn a_clear_and_then_a_load_give_the_loaded_projects_amounts() {
    let _g = locked();
    let f = fixture_with_project();
    let b = saved_project(f, 20);
    let a = saved_project(f, 10);
    let project = FakeProject::new();
    project.set(&a);
    let r = placed(f, project, true);
    assert_eq!(amount(&r.l.core, 1, 2), 10);
    zero_kit(&r.l.core, 7);
    stock_built();
    passes(&r, 2);
    zero_all(&r.l.core);
    sound_load(&r.l.core);
    for kits in [0..50, 50..129] {
        kits.for_each(loader_ran_on);
        pass(&r.l);
    }
    assert_eq!(r.project.bytes_now(), a, "no write without a save");
    loader_ran_on(1);
    r.tell(BEFORE_FREEZE);
    assert_eq!(r.project.bytes_now(), a);
    assert_eq!(logged(&r.l.core, LOADED_SINCE), 1);
    r.project.set(&b);
    r.tell(INSTALLED);
    assert_eq!(amount(&r.l.core, 1, 2), 20);
    assert_eq!(amount(&r.l.core, 7, 0), 0, "B was saved with zeros");
    r.l.unload(0);
}

/// A kit reload, the pass that works it off, then CREATE NEW: every amount is zero, and stays zero at a later `installed`.
#[test]
fn a_new_project_after_a_kit_reload_is_silent_and_stays_so() {
    let _g = locked();
    let r = placed(fixture_with_project(), FakeProject::new(), true);
    loader_ran_on(LIVE as usize);
    passes(&r, 2);
    zero_all(&r.l.core);
    stock_built();
    r.project.set(&[]);
    r.tell(INSTALLED);
    passes(&r, 6);
    assert!((0..=128).all(|k| (0..16).all(|t| amount(&r.l.core, k, t) == 0)));
    turn(&r.l.core, 4, 1, 33);
    r.tell(INSTALLED);
    assert_eq!(amount(&r.l.core, 4, 1), 33, "installed again: unchanged");
    assert_eq!(amount(&r.l.core, 4, 2), 0);
    r.l.unload(0);
}

/// MANAGE PROJECTS > CLEAR of the current slot: the initialiser ran, the kits in RAM did not change, and the next save writes them.
#[test]
fn a_clear_of_the_current_slot_leaves_the_amounts_in_ram() {
    let _g = locked();
    let r = placed(fixture_with_project(), FakeProject::new(), true);
    turn(&r.l.core, 2, 0, 44);
    stock_built();
    r.project.set(&[]);
    r.tell(INSTALLED);
    assert_eq!(amount(&r.l.core, 2, 0), 44);
    r.tell(BEFORE_FREEZE);
    let saved = r.project.bytes_now();
    r.project.set(&[]);
    stock_built();
    loader_ran_on(2);
    zero_kit(&r.l.core, 2);
    r.project.set(&saved);
    r.tell(INSTALLED);
    assert_eq!(
        amount(&r.l.core, 2, 0),
        44,
        "a load and a build in one pass count as a load"
    );
    r.l.unload(0);
}

/// A restart: neither the loader nor the initialiser ran before `installed`, so the project counts as existing and every kit gets its saved amounts.
#[test]
fn a_restart_gives_every_kit_its_saved_amounts() {
    let _g = locked();
    let f = fixture_with_project();
    let project = FakeProject::new();
    project.set(&saved_project(f, 25));
    let r = placed(f, project, true);
    assert_eq!(amount(&r.l.core, 1, 2), 25);
    assert_eq!(amount(&r.l.core, LIVE, 2), 0);
    r.l.unload(0);
}

/// An effect that leaves keeps its amounts in the kits and in the part, and they are not replaced by the device's when it comes back; the same over a reload of fx, also in a
/// new project that was never saved.
#[test]
fn an_unload_and_a_reload_keep_the_amounts_of_all_kits() {
    let _g = locked();
    let f = fixture_with_project();
    let project = FakeProject::new();
    let r = placed(f, project, true);
    zero_all(&r.l.core);
    stock_built();
    r.tell(INSTALLED);
    turn(&r.l.core, LIVE, 3, 40);
    passes(&r, 2);
    r.l.unload(0);
    assert_eq!(r.l.load(0, &r.f.a2), dkrt_sdk::OK);
    pass(&r.l);
    assert_eq!(amount(&r.l.core, LIVE, 3), 40);
    assert_eq!(amount(&r.l.core, 5, 3), 0);
    r.l.driver.with_instance(|fx| {
        <dkrt_svc_fx::fx::Fx as dkrt_abi::provider::Provider<FakeCore>>::stop(fx, &r.l.core)
    });
    r.l.unload(0);
    let new = placed(f, project, true);
    assert_eq!(amount(&new.l.core, LIVE, 3), 40);
    assert_eq!(amount(&new.l.core, 5, 3), 0, "not the device's");
    new.l.unload(0);
}

/// The Load Kit list reads kit files with the stock loader, one after the other, and assigns nothing: the live kit keeps its amounts. The assignment can come after the loads are
/// over (the stock job runs later): the live kit then gets the device's amounts.
#[test]
fn kit_files_read_for_the_list_keep_the_amounts_and_a_later_assignment_gives_the_start_value() {
    let _g = locked();
    let r = placed(fixture_with_project(), FakeProject::new(), true);
    turn(&r.l.core, LIVE, 3, 40);
    pass(&r.l);
    for _ in 0..3 {
        sound_load(&r.l.core);
        passes(&r, 8);
        assert_eq!(amount(&r.l.core, LIVE, 3), 40, "list row read");
    }
    kit_assigned(&r.l.core);
    pass(&r.l);
    assert!((0..16).all(|t| amount(&r.l.core, LIVE, t) == i32::from(DEVICE)));
    r.l.unload(0);
}

/// The live kit: a preset load keeps the track's amount, Load Kit gives the device's, and the zero of a clear is neither overwritten nor taken back by a later load.
#[test]
fn a_sound_load_keeps_the_amount_a_kit_load_gives_the_start_value_and_a_clear_stays() {
    let _g = locked();
    let r = placed(fixture_with_project(), FakeProject::new(), true);
    turn(&r.l.core, LIVE, 3, 40);
    pass(&r.l);
    turn(&r.l.core, LIVE, 3, 0);
    sound_load(&r.l.core);
    passes(&r, 8);
    assert_eq!(amount(&r.l.core, LIVE, 3), 40, "load preset");
    sound_load(&r.l.core);
    kit_assigned(&r.l.core);
    passes(&r, 8);
    assert!((0..16).all(|t| amount(&r.l.core, LIVE, t) == i32::from(DEVICE)));
    turn(&r.l.core, LIVE, 3, 0);
    passes(&r, 8);
    assert_eq!(amount(&r.l.core, LIVE, 3), 0, "a clear stays");
    turn(&r.l.core, LIVE, 4, 0);
    sound_load(&r.l.core);
    passes(&r, 8);
    assert_eq!(amount(&r.l.core, LIVE, 3), 0, "and is not taken back");
    assert_eq!(amount(&r.l.core, LIVE, 4), i32::from(DEVICE));
    r.l.unload(0);
}

/// A part that holds the knob values only (what an earlier build saved) and an entry of a newer build: both stay as they are, byte for byte, and the amounts get an entry.
#[test]
fn entries_that_are_not_the_amounts_are_kept_as_they_are() {
    let _g = locked();
    let f = fixture_with_project();
    let r = placed(f, FakeProject::new(), false);
    // room for the knob entry with one kit, not for a second entry
    r.project.cap.set(27);
    set_word(&r.l.core, 5, 0, 0, 0x1234);
    r.tell(BEFORE_FREEZE);
    let mut earlier = r.project.bytes_now();
    assert_eq!(entries(&earlier).len(), 1);
    r.l.unload(0);
    let mut newer = vec![0xff, 0xff, 0xff, 0xf0, 0, 0];
    newer.resize(22, 0);
    earlier.extend(&newer);
    let project = FakeProject::new();
    project.set(&earlier);
    let r = placed(f, project, true);
    assert_eq!(word(&r.l.core, 5, 0, 0), 0x1234);
    assert_eq!(amount(&r.l.core, 5, 0), i32::from(DEVICE));
    r.tell(BEFORE_FREEZE);
    let now = entries(&r.project.bytes_now());
    assert_eq!(now.len(), 3);
    for (key, _, _, bytes) in entries(&earlier) {
        let kept = now.iter().find(|e| e.0 == key).expect("the entry");
        assert_eq!(kept.3, bytes);
    }
    r.l.unload(0);
}

/// A part with no room refuses the amounts whole: it keeps its bytes, and the user is told. The reserve counts the entry of the amounts beside the knobs'.
#[test]
fn a_refused_save_of_the_amounts_leaves_the_part_and_is_reported() {
    let _g = locked();
    let r = placed(fixture_with_project(), FakeProject::new(), false);
    assert_eq!(r.project.reserve.get(), 2 * 2326 + 1);
    r.tell(BEFORE_FREEZE);
    let before = r.project.bytes_now();
    assert_eq!(
        entries(&before).len(),
        2,
        "a line for no kit, and written all the same"
    );
    r.project.cap.set(before.len());
    turn(&r.l.core, 9, 0, 1);
    r.tell(BEFORE_FREEZE);
    assert_eq!(r.project.bytes_now(), before);
    assert_eq!(logged(&r.l.core, FULL), 1);
    r.l.unload(0);
}

/// Another kit becomes the live one, as at a pattern change.
fn select_kit(core: &FakeCore, kit: u32) {
    unsafe { core.wr(KIT_CELL, DATA + KIT_BASE + kit * STRIDE) }
}

/// An effect that left its cell (routed to the master, unloaded) keeps its amounts in the kits: a preset load keeps the track's amount, a Load Kit gives the start value,
/// and a save writes them.
#[test]
fn the_amounts_of_an_effect_that_left_its_cell_follow_loads_and_saves() {
    let _g = locked();
    let r = placed(fixture_with_project(), FakeProject::new(), true);
    turn(&r.l.core, LIVE, 3, 40);
    turn(&r.l.core, 1, 3, 50);
    pass(&r.l);
    r.l.unload(0);
    assert_eq!(sends_used(&r.l), 0);
    pass(&r.l);
    turn(&r.l.core, LIVE, 3, 0);
    sound_load(&r.l.core);
    passes(&r, 8);
    assert_eq!(amount(&r.l.core, LIVE, 3), 40, "load preset");
    r.tell(BEFORE_FREEZE);
    let saved = r.project.bytes_now();
    kit_assigned(&r.l.core);
    passes(&r, 8);
    assert_eq!(amount(&r.l.core, LIVE, 3), i32::from(DEVICE), "load kit");
    r.project.set(&saved);
    r.tell(INSTALLED);
    assert_eq!(r.l.load(0, &r.f.a2), dkrt_sdk::OK);
    pass(&r.l);
    assert_eq!(amount(&r.l.core, 1, 3), 50);
    r.l.unload(0);
}

/// A preset load and then a pattern change before the loads count as over: the kit of the load gets its amount back, and the other kit is as it was.
#[test]
fn a_pattern_change_after_a_preset_load_leaves_the_amount_in_its_kit() {
    let _g = locked();
    let r = placed(fixture_with_project(), FakeProject::new(), true);
    turn(&r.l.core, LIVE, 3, 40);
    turn(&r.l.core, 1, 3, 90);
    pass(&r.l);
    turn(&r.l.core, LIVE, 3, 0);
    sound_load(&r.l.core);
    pass(&r.l);
    select_kit(&r.l.core, 1);
    passes(&r, 8);
    assert_eq!(amount(&r.l.core, LIVE, 3), 40);
    assert_eq!(amount(&r.l.core, 1, 3), 90);
    r.l.unload(0);
}

/// A save before the loads count as over takes the amount the track had.
#[test]
fn a_save_after_a_preset_load_takes_the_amount_the_track_had() {
    let _g = locked();
    let r = placed(fixture_with_project(), FakeProject::new(), true);
    turn(&r.l.core, LIVE, 3, 40);
    pass(&r.l);
    turn(&r.l.core, LIVE, 3, 0);
    sound_load(&r.l.core);
    r.tell(BEFORE_FREEZE);
    let saved = r.project.bytes_now();
    r.project.set(&saved);
    zero_all(&r.l.core);
    r.tell(INSTALLED);
    assert_eq!(amount(&r.l.core, LIVE, 3), 40);
    r.l.unload(0);
}

/// The part has room for the entries of the placed effects only: the parked knob values are refused, not the placed amounts.
#[test]
fn the_entries_of_the_placed_effects_come_before_the_parked_ones() {
    let _g = locked();
    let r = placed(fixture_with_project(), FakeProject::new(), false);
    turn(&r.l.core, 1, 2, 30);
    r.tell(BEFORE_FREEZE);
    let placed_only = r.project.bytes_now().len();
    r.project.set(&[]);
    assert_eq!(r.l.load(1, &r.f.b), dkrt_sdk::OK);
    pass(&r.l);
    set_word(&r.l.core, 5, 1, 0, 0x1234);
    r.l.unload(1);
    r.tell(BEFORE_FREEZE);
    r.project.set(&[]);
    r.project.cap.set(placed_only + 10);
    r.tell(BEFORE_FREEZE);
    assert_eq!(logged(&r.l.core, FULL), 1);
    let saved = r.project.bytes_now();
    assert_eq!(entries(&saved).len(), 2);
    zero_all(&r.l.core);
    r.project.set(&saved);
    r.tell(INSTALLED);
    assert_eq!(amount(&r.l.core, 1, 2), 30);
    r.l.unload(0);
}

/// The last save, when fx stops, tells what it could not keep, as a save of the project does: the knob values and the send amounts.
#[test]
fn a_refused_save_at_stop_is_shown() {
    let _g = locked();
    let r = placed(fixture_with_project(), FakeProject::new(), false);
    r.project.cap.set(0);
    let before = HOST_TOASTS.load(Ordering::Relaxed);
    r.l.driver.with_instance(|fx| {
        <dkrt_svc_fx::fx::Fx as dkrt_abi::provider::Provider<FakeCore>>::stop(fx, &r.l.core)
    });
    assert_eq!(logged(&r.l.core, FULL), 2);
    assert_eq!(HOST_TOASTS.load(Ordering::Relaxed) - before, 2);
    r.l.unload(0);
}

/// LOAD TO ALL EMPTY PATTERNS copies the loaded kit, which holds no amounts of its own, into the kits of the empty patterns: they get the start value, for the effects in a cell
/// and the ones that left, and the other kits stay.
#[test]
fn a_kit_copied_into_empty_patterns_gets_the_start_value() {
    let _g = locked();
    let r = placed(fixture_with_project(), FakeProject::new(), true);
    turn(&r.l.core, LIVE, 3, 40);
    turn(&r.l.core, 1, 3, 50);
    pass(&r.l);
    for left in [false, true] {
        if left {
            r.l.unload(0);
        }
        for k in [2, 127] {
            zero_kit(&r.l.core, k);
            copied_to(k as usize);
        }
        pass(&r.l);
        for k in [2, 127] {
            assert!((0..16).all(|t| amount(&r.l.core, k, t) == i32::from(DEVICE)));
        }
        assert_eq!(amount(&r.l.core, LIVE, 3), 40);
        assert_eq!(amount(&r.l.core, 1, 3), 50);
    }
}

/// A Load Kit into a kit that is no longer the live one at the next pass (a queued pattern change): that kit gets the start value and the live one is as it was, also with
/// a preset load still to settle, seen by a pass or not.
#[test]
fn a_kit_load_stays_with_its_kit_when_the_live_kit_changes_before_the_pass() {
    let _g = locked();
    let r = placed(fixture_with_project(), FakeProject::new(), true);
    for settle in [None, Some(true), Some(false)] {
        select_kit(&r.l.core, LIVE);
        turn(&r.l.core, LIVE, 3, 40);
        turn(&r.l.core, 1, 3, 90);
        pass(&r.l);
        if let Some(seen) = settle {
            turn(&r.l.core, LIVE, 3, 0);
            sound_load(&r.l.core);
            if seen {
                pass(&r.l);
            }
        }
        kit_assigned(&r.l.core);
        select_kit(&r.l.core, 1);
        passes(&r, 8);
        for t in 0..16 {
            assert_eq!(amount(&r.l.core, LIVE, t), i32::from(DEVICE), "{settle:?}");
        }
        assert_eq!(amount(&r.l.core, 1, 3), 90, "{settle:?}");
    }
    r.l.unload(0);
}
