//! The record part of another service, over the fake store: the part is a closure that gets the owner, as the file's tick gives the real part the exports (the call between two services runs module code, which only a device
//! runs: the host assembly tier cannot). The cases of the byte rules and of the room are unit tests of `dkp` and `RecordPart`; here the owner's order of work.
use crate::save_order::value_of;
use crate::*;
use dkrt_abi::core_api::ModuleFn;
use dkrt_abi::module_callback::ModuleCallback;
use dkrt_sdk::proto::E_SET_FULL;
use dkrt_sdk::{E_BUSY, E_NOT_FOUND, E_RANGE, OK};
use dkrt_svc_project::dkp::{self, AREA};
use dkrt_svc_project::*;
use dkrt_test_support::FakeCore;

const TAG: u8 = 3;
/// The settings of a project that is already inside a reserve of 4000 bytes.
const INSIDE_THE_RESERVE: usize = (AREA - 4000) / 1000 + 1;

/// A saved project that is `keys` thousand bytes large: the keys `k0`, `k1`, ... of the owner.
fn full_file(keys: usize) -> Vec<u8> {
    let names: Vec<Vec<u8>> = (0..keys)
        .map(|i| format!("test/owner/k{i}").into_bytes())
        .collect();
    let value = vec![5u8; 1000];
    let data: Vec<(&[u8], &[u8])> = names.iter().map(|n| (&n[..], &value[..])).collect();
    file_bytes(12, b"SONG", 7, 1, &data)
}

unsafe extern "C" fn nothing(_: *mut u8, _: u32) {}

pub(crate) fn callback() -> ModuleCallback {
    let core = FakeCore::new();
    let f: ModuleFn = nothing;
    unsafe { ModuleCallback::of(&core, 1, f, core::ptr::null_mut()) }.unwrap()
}

/// The part under test: what it writes at a freeze, and what it saw.
#[derive(Default)]
pub(crate) struct Part {
    /// The bytes written at `before_freeze` (version byte first); none writes nothing.
    freeze: Option<Vec<u8>>,
    /// The bytes it read at each `installed`.
    seen: Vec<Vec<u8>>,
    events: Vec<u32>,
    /// The slot that was current at each `before_freeze`.
    frozen_for: Vec<u32>,
    /// The answer of its calls: `E_NOT_FOUND` is a module that left.
    status: i32,
}

impl Part {
    fn call(&mut self, p: &mut ProjectService<Fake>, event: u32) {
        self.events.push(event);
        if event == PART_INSTALLED {
            self.seen
                .push(p.part_bytes(TAG).map(<[u8]>::to_vec).unwrap_or_default());
        } else if let Some(bytes) = &self.freeze {
            self.frozen_for.push(p.current().unwrap().0);
            // the whole replacement of its bytes, as a part that rewrites its record does
            let old = p.part_bytes(TAG).unwrap().len();
            if p.part_bytes(TAG).unwrap() != &bytes[..] {
                if let Ok(window) = p.part_splice(TAG, 0, old, bytes.len()) {
                    window.copy_from_slice(bytes);
                }
            }
        }
    }
}

impl Rig {
    /// The file's tick: the calls that are due, outside the owner's borrow, then the owner is told how each ended.
    fn fire(&mut self, part: &mut Part) {
        while let Some(call) = self.p.take_part_call() {
            part.call(&mut self.p, call.event());
            self.p.part_fired(&call, part.status);
        }
    }
    /// A tick of the file, then the service's pass.
    fn tick(&mut self, part: &mut Part) {
        self.fire(part);
        self.pass();
    }
    pub(crate) fn settle_with(&mut self, part: &mut Part) {
        for _ in 0..200 {
            self.tick(part);
            if !self.p.busy() && !self.f().posted {
                return;
            }
        }
        panic!("the service did not settle");
    }
    fn load_with(&mut self, part: &mut Part, slot: u32) {
        self.hook_slot(slot);
        self.settle_with(part);
    }
    fn stored(&mut self, slot: u32, name: &[u8]) -> Vec<u8> {
        self.f().store[&path(slot, name)].clone()
    }
}

#[test]
fn a_part_that_registers_when_a_project_is_current_is_told_once_and_one_that_registers_first_at_the_load(
) {
    let mut late = Rig::new();
    late.rec(12, b"A", 1);
    late.f().store.insert(
        path(12, b"A"),
        file_with_parts(12, b"A", 1, 1, &[], &[(TAG, b"\x01x")]),
    );
    late.load(12);
    let mut part = Part::default();
    assert_eq!(late.p.part_register(TAG, callback()), OK);
    late.settle_with(&mut part);
    assert_eq!(
        (part.events.clone(), part.seen.clone()),
        (vec![PART_INSTALLED], vec![b"\x01x".to_vec()])
    );

    let mut early = Rig::new();
    early.rec(12, b"A", 1);
    early.f().store.insert(
        path(12, b"A"),
        file_with_parts(12, b"A", 1, 1, &[], &[(TAG, b"\x01y")]),
    );
    let mut part = Part::default();
    assert_eq!(early.p.part_register(TAG, callback()), OK);
    early.settle_with(&mut part);
    assert!(part.events.is_empty(), "no project is current yet");
    early.load_with(&mut part, 12);
    assert_eq!(part.seen, vec![b"\x01y".to_vec()]);
}

#[test]
fn the_parts_bytes_are_saved_with_a_stock_save_and_come_back_at_the_load() {
    let mut r = Rig::new();
    r.rec(12, b"SONG", 7);
    let mut part = Part {
        freeze: Some(b"\x01kits".to_vec()),
        ..Part::default()
    };
    r.p.part_register(TAG, callback());
    r.load_with(&mut part, 12);
    r.hook_save(12);
    r.settle_with(&mut part);
    assert_eq!(part.events, vec![PART_INSTALLED, PART_BEFORE_FREEZE]);
    let head = dkp::check(&r.stored(12, b"SONG"), DEV).unwrap();
    assert_eq!(
        head.counter, 1,
        "the part's bytes made the image changed, so it was written"
    );
    assert_eq!(dkp::part(&r.stored(12, b"SONG"), TAG), b"\x01kits");
    // a restart: a new service, a part that registers at the power-on, the same bytes at its first install
    r.restart();
    let mut again = Part::default();
    r.p.part_register(TAG, callback());
    r.load_with(&mut again, 12);
    assert_eq!(again.seen, vec![b"\x01kits".to_vec()]);
}

#[test]
fn the_part_is_asked_before_anything_waits_and_a_repeat_changes_nothing() {
    let mut r = Rig::new();
    r.rec(12, b"SONG", 7);
    let mut part = Part {
        freeze: Some(b"\x01a".to_vec()),
        ..Part::default()
    };
    r.p.part_register(TAG, callback());
    r.load_with(&mut part, 12);
    r.hook_save(12);
    // without the tick that fires the call the service waits: nothing is listed or written
    for _ in 0..5 {
        r.pass();
    }
    assert!(!r.f().store.contains_key(&path(12, b"SONG")));
    assert!(r.p.busy(), "the call is due");
    r.settle_with(&mut part);
    let first = r.stored(12, b"SONG");
    // a second save with the same bytes: the part writes nothing new, so nothing is written
    let commits = r.f().commits;
    r.hook_save(12);
    r.settle_with(&mut part);
    assert_eq!(r.f().commits, commits);
    assert_eq!(r.stored(12, b"SONG"), first);
    assert_eq!(
        part.events
            .iter()
            .filter(|e| **e == PART_BEFORE_FREEZE)
            .count(),
        2
    );
}

#[test]
fn the_snapshot_is_the_part_of_the_first_pass_after_the_save_hook_and_a_later_change_waits_for_the_next_save(
) {
    let mut r = Rig::new();
    r.rec_live(12, b"SONG", 7);
    let mut part = Part {
        freeze: Some(b"\x01one".to_vec()),
        ..Part::default()
    };
    r.p.part_register(TAG, callback());
    r.load_with(&mut part, 12);
    r.hook_save(12);
    // the pass that takes the hook's record makes the call due; the next tick fires it, with no wait for the firmware's list
    r.tick(&mut part);
    r.tick(&mut part);
    assert_eq!(part.events, vec![PART_INSTALLED, PART_BEFORE_FREEZE]);
    // the part changes after that pass: the file holds the snapshot
    part.freeze = Some(b"\x01two".to_vec());
    r.settle_with(&mut part);
    assert_eq!(dkp::part(&r.stored(12, b"SONG"), TAG), b"\x01one");
    // the next stock save takes the next snapshot
    r.hook_save(12);
    r.settle_with(&mut part);
    assert_eq!(dkp::part(&r.stored(12, b"SONG"), TAG), b"\x01two");
}

#[test]
fn a_file_with_no_change_by_the_part_is_written_as_it_was_before_parts_existed() {
    let mut r = Rig::new();
    r.rec(12, b"SONG", 7);
    r.f().store.insert(
        path(12, b"SONG"),
        file_bytes(12, b"SONG", 7, 1, &[(b"test/owner/k", b"saved")]),
    );
    let mut part = Part::default();
    r.p.part_register(TAG, callback());
    r.load_with(&mut part, 12);
    assert_eq!(r.put(b"k", b"changed"), OK);
    r.hook_save(12);
    r.settle_with(&mut part);
    assert_eq!(
        r.stored(12, b"SONG"),
        file_bytes(12, b"SONG", 7, 2, &[(b"test/owner/k", b"changed")])
    );
}

#[test]
fn bytes_of_a_tag_or_version_nobody_reads_stay_through_load_and_save() {
    let mut r = Rig::new();
    r.rec(12, b"SONG", 7);
    let parts: &[(u8, &[u8])] = &[(9, b"\xfftomorrow"), (TAG, b"\x63newer")];
    r.f().store.insert(
        path(12, b"SONG"),
        file_with_parts(12, b"SONG", 7, 1, &[(b"test/owner/k", b"v")], parts),
    );
    // no part registered: a change of the settings writes the file with every part byte as it was
    r.load(12);
    assert_eq!(r.put(b"k", b"w"), OK);
    r.hook_save(12);
    r.settle();
    assert_eq!(
        r.stored(12, b"SONG"),
        file_with_parts(12, b"SONG", 7, 2, &[(b"test/owner/k", b"w")], parts)
    );
    // a registered part that reads version 0x63 and writes nothing keeps them too
    let mut part = Part::default();
    r.p.part_register(TAG, callback());
    r.settle_with(&mut part);
    assert_eq!(part.seen, vec![b"\x63newer".to_vec()]);
    assert_eq!(r.put(b"k", b"x"), OK);
    r.hook_save(12);
    r.settle_with(&mut part);
    assert_eq!(
        r.stored(12, b"SONG"),
        file_with_parts(12, b"SONG", 7, 3, &[(b"test/owner/k", b"x")], parts)
    );
}

#[test]
fn two_projects_hold_their_own_bytes_and_a_save_as_takes_them_along() {
    let mut r = Rig::new();
    r.rec(4, b"ONE", 1);
    r.rec(5, b"TWO", 2);
    r.rec(9, b"COPY", 3);
    r.f().store.insert(
        path(4, b"ONE"),
        file_with_parts(4, b"ONE", 1, 1, &[], &[(TAG, b"\x01one")]),
    );
    r.f().store.insert(
        path(5, b"TWO"),
        file_with_parts(5, b"TWO", 2, 1, &[], &[(TAG, b"\x01two")]),
    );
    let mut part = Part::default();
    r.p.part_register(TAG, callback());
    r.load_with(&mut part, 4);
    r.load_with(&mut part, 5);
    r.load_with(&mut part, 4);
    assert_eq!(
        part.seen,
        vec![
            b"\x01one".to_vec(),
            b"\x01two".to_vec(),
            b"\x01one".to_vec()
        ]
    );
    // save-as into slot 9: stock keeps the live stamp; the image of slot 4 is adopted, and the file of slot 9 holds its part
    r.live(b"COPY", 1);
    r.hook_save(9);
    r.settle_with(&mut part);
    assert_eq!(dkp::part(&r.stored(9, b"COPY"), TAG), b"\x01one");
    assert_eq!(dkp::part(&r.stored(5, b"TWO"), TAG), b"\x01two");
}

#[test]
fn a_part_that_does_not_fit_gets_one_refusal_and_the_image_as_it_was() {
    let mut r = Rig::new();
    r.rec(12, b"SONG", 7);
    r.f().store.insert(path(12, b"SONG"), full_file(15));
    let mut part = Part::default();
    r.p.part_register(TAG, callback());
    r.load_with(&mut part, 12);
    let used = dkp::head_of(&r.p.live_image().0).used as usize;
    let before = r.p.live_image().0[..used].to_vec();
    let wanted = AREA - used + 1;
    assert_eq!(r.p.part_splice(TAG, 0, 0, wanted).err(), Some(E_SET_FULL));
    assert_eq!(&r.p.live_image().0[..used], &before[..]);
    assert_eq!(r.p.status() & ST_DIRTY, 0);
}

#[test]
fn the_reserve_keeps_the_settings_out_of_the_parts_room_until_the_part_asks_for_none() {
    // a project saved before the update: already inside the 4000 bytes the part will ask for
    let mut r = Rig::new();
    r.rec(12, b"SONG", 7);
    r.f()
        .store
        .insert(path(12, b"SONG"), full_file(INSIDE_THE_RESERVE));
    r.load(12);
    // no part: a put that fits is accepted (the behaviour as it always was)
    assert_eq!(r.put(b"c", &[1u8; 200]), OK);
    assert_eq!(r.put(b"c", b""), OK);
    assert_eq!(r.p.part_register(TAG, callback()), OK);
    assert_eq!(r.p.part_reserve(TAG, 4000), OK);
    // the same put that grows is refused now; puts that do not grow are not: same size, smaller, and a removal; nothing is removed or refused at load
    assert_eq!(r.put(b"c", &[1u8; 200]), E_SET_FULL);
    assert_eq!(r.put(b"k0", &[6u8; 1000]), OK);
    assert_eq!(r.put(b"k0", &[6u8; 500]), OK);
    assert_eq!(
        r.put(b"k0", &[6u8; 1000]),
        E_SET_FULL,
        "growing again is growth, even to the size it had"
    );
    assert_eq!(r.put(b"k0", &[6u8; 1020]), E_SET_FULL);
    assert_eq!(r.p.scope_remove(OWNER, b"k1"), OK);
    // a reserve of 0 is no reserve
    assert_eq!(r.p.part_reserve(TAG, 0), OK);
    assert_eq!(r.put(b"c", &[1u8; 200]), OK);
    // the part uses what is really free, the room kept for it too
    assert_eq!(r.p.part_reserve(TAG, 4000), OK);
    let used = dkp::head_of(&r.p.live_image().0).used as usize;
    assert!(r.p.part_splice(TAG, 0, 0, AREA - used - 3).is_ok());
    // the part keeps 100 bytes
    assert!(r.p.part_splice(TAG, 0, AREA - used - 3, 100).is_ok());
    assert_eq!(
        r.put(b"k0", &[7u8; 1000]),
        E_SET_FULL,
        "the reserve still holds while it is registered"
    );
    assert_eq!(r.p.part_reserve(TAG, 0), OK);
    assert_eq!(r.put(b"k0", &[7u8; 1000]), OK);
}

#[test]
fn a_part_whose_service_went_away_is_forgotten_and_gives_the_reserve_back() {
    let mut r = Rig::new();
    r.rec(12, b"SONG", 7);
    r.f()
        .store
        .insert(path(12, b"SONG"), full_file(INSIDE_THE_RESERVE));
    r.p.part_register(TAG, callback());
    r.p.part_reserve(TAG, 4000);
    let mut part = Part {
        status: E_NOT_FOUND,
        ..Part::default()
    };
    r.load_with(&mut part, 12);
    assert_eq!(part.events, vec![PART_INSTALLED]);
    assert_eq!(
        r.put(b"c", &[1u8; 1020]),
        OK,
        "the reserve left with the part"
    );
}

#[test]
fn the_calls_of_a_part_with_a_wrong_tag_or_no_registration_are_refused() {
    let mut r = Rig::new();
    r.rec(12, b"SONG", 7);
    assert_eq!(r.p.part_register(2, callback()), E_RANGE);
    assert_eq!(r.p.part_splice(TAG, 0, 0, 1).err(), Some(E_NOT_FOUND));
    r.p.part_register(TAG, callback());
    assert_eq!(r.p.part_register(4, callback()), E_BUSY);
    assert_eq!(
        r.p.part_bytes(TAG).err(),
        Some(dkrt_sdk::proto::E_SET_OFF),
        "no project is current"
    );
}

#[test]
fn the_part_is_asked_for_the_project_whose_image_the_save_freezes() {
    let mut r = Rig::new();
    r.rec(4, b"ONE", 1);
    r.f().store.insert(
        path(4, b"ONE"),
        file_with_parts(4, b"ONE", 1, 1, &[], &[(TAG, b"\x01one")]),
    );
    r.rec(5, b"TWO", 2);
    r.f().store.insert(
        path(5, b"TWO"),
        file_with_parts(5, b"TWO", 2, 1, &[], &[(TAG, b"\x01two")]),
    );
    let mut part = Part {
        freeze: Some(b"\x01live".to_vec()),
        ..Part::default()
    };
    r.p.part_register(TAG, callback());
    r.load_with(&mut part, 4);
    // the firmware loads project 5: the live project is another one than the image of 4
    r.live(b"TWO", 2);
    // the load of 5 waits for a live operation, and the user saves 5 meanwhile: the image of 4 is still the bound one
    r.f().live_op = 1;
    r.hook_slot(5);
    for _ in 0..3 {
        r.tick(&mut part);
    }
    r.hook_save(5);
    for _ in 0..3 {
        r.tick(&mut part);
    }
    assert_eq!(
        part.frozen_for,
        Vec::<u32>::new(),
        "not asked for 4's image"
    );
    r.f().live_op = 0;
    r.settle_with(&mut part);
    assert_eq!(part.frozen_for, vec![5]);
    // the order: the call, then the part's bytes in the image, then the freeze
    assert_eq!(dkp::part(&r.stored(5, b"TWO"), TAG), b"\x01live");
    assert_eq!(dkp::part(&r.stored(4, b"ONE"), TAG), b"\x01one");
}

#[test]
fn a_save_that_is_dropped_does_not_ask_the_part() {
    let mut r = Rig::new();
    r.rec(12, b"SONG", 7);
    let mut part = Part::default();
    r.p.part_register(TAG, callback());
    r.load_with(&mut part, 12);
    r.hook_save(200);
    r.settle_with(&mut part);
    assert_eq!(part.events, vec![PART_INSTALLED]);
}

#[test]
fn a_part_that_answers_an_error_other_than_not_found_is_logged_and_kept() {
    let mut r = Rig::new();
    r.rec(12, b"SONG", 7);
    let mut part = Part {
        status: E_RANGE,
        ..Part::default()
    };
    r.p.part_register(TAG, callback());
    r.load_with(&mut part, 12);
    assert_eq!(
        r.f().last(dkrt_sdk::logk::PROJECT_IGNORED),
        [
            PART_INSTALLED,
            dkp::Ignore::PartFailed as u32,
            E_RANGE as u32,
            0,
            0
        ]
    );
    assert!(r.p.part_reserve(TAG, 0) == OK, "the part stays registered");
}

#[test]
fn a_load_of_the_open_project_gives_the_part_its_saved_bytes_again_once() {
    let mut r = Rig::new();
    r.rec(12, b"SONG", 7);
    r.f().store.insert(
        path(12, b"SONG"),
        file_with_parts(12, b"SONG", 7, 1, &[], &[(TAG, b"\x01x")]),
    );
    let mut part = Part::default();
    r.p.part_register(TAG, callback());
    r.live(b"SONG", 0x40);
    r.load_with(&mut part, 12);
    // the part changes its bytes in the live image; the user loads the open project again (another live stamp)
    r.p.part_splice(TAG, 0, 2, 4)
        .unwrap()
        .copy_from_slice(b"\x01zzz");
    r.live(b"SONG", 0x41);
    r.load_with(&mut part, 12);
    assert_eq!(part.events, vec![PART_INSTALLED, PART_INSTALLED]);
    assert_eq!(part.seen, vec![b"\x01x".to_vec(); 2]);
}

/// Projects 4 and 5 with a part each, the part registered and project 4 loaded.
fn two_with_parts() -> (Rig, Part) {
    let mut r = Rig::new();
    for (slot, name, stamp, bytes) in [(4u32, b"ONE", 1u32, b"\x01one"), (5, b"TWO", 2, b"\x01two")]
    {
        r.rec(slot, name, stamp);
        r.f().store.insert(
            path(slot, name),
            file_with_parts(slot as u8, name, stamp, 1, &[], &[(TAG, bytes)]),
        );
    }
    let mut part = Part::default();
    r.p.part_register(TAG, callback());
    r.load_with(&mut part, 4);
    (r, part)
}

impl Rig {
    fn ticks(&mut self, part: &mut Part) {
        for _ in 0..6 {
            self.tick(part);
        }
    }
}

#[test]
fn a_save_that_starts_while_the_load_before_it_is_held_busy_is_asked_for_its_own_project() {
    let (mut r, mut part) = two_with_parts();
    r.f()
        .read_script
        .insert(path(5, b"TWO"), [None, Some(E_BUSY)].into_iter().collect());
    r.hook_slot(5);
    r.ticks(&mut part);
    assert_eq!(r.p.slot(), 4, "the load waits for the store");
    part.freeze = Some(b"\x01mine".to_vec());
    r.hook_start(5);
    r.ticks(&mut part);
    r.f().now += 5000;
    r.settle_with(&mut part);
    r.hook_exit(5);
    r.settle_with(&mut part);
    assert_eq!(dkp::part(&r.stored(5, b"TWO"), TAG), b"\x01mine");
    assert_eq!(dkp::part(&r.stored(4, b"ONE"), TAG), b"\x01one");
}

#[test]
fn a_save_the_part_was_not_asked_for_writes_the_settings_and_says_that_the_part_is_old() {
    let (mut r, mut part) = two_with_parts();
    part.freeze = Some(b"\x01mine".to_vec());
    assert_eq!(r.put(b"k", b"kept"), OK);
    // the entry's hook was not seen: the exit alone
    r.hook_exit(4);
    r.settle_with(&mut part);
    let file = r.stored(4, b"ONE");
    assert_eq!(value_of(&r, &path(4, b"ONE")), b"kept");
    assert_eq!(
        dkp::part(&file, TAG),
        b"\x01one",
        "the part is kept as it was"
    );
    assert_eq!(r.f().toasts, [dkp::TOAST_PART_NOT_SAVED]);
}

#[test]
fn a_first_save_whose_live_record_lags_at_the_entry_asks_when_the_record_is_there() {
    let (mut r, mut part) = two_with_parts();
    r.live(b"NEW", 0x70);
    r.hook_slot(u32::MAX);
    r.settle_with(&mut part);
    r.rec(20, b"NEW", 0x70);
    r.hook_slot(20);
    part.freeze = Some(b"\x01mine".to_vec());
    r.hook_start(20);
    r.live(b"ONE", 1);
    r.ticks(&mut part);
    r.live(b"NEW", 0x70);
    r.ticks(&mut part);
    r.hook_exit(20);
    r.settle_with(&mut part);
    assert_eq!(dkp::part(&r.stored(20, b"NEW"), TAG), b"\x01mine");
    assert!(r.f().toasts.is_empty());
}
