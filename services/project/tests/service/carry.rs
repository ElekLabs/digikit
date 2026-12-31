//! The state a reload carries, over the fake: bytes that are refused are told (one log line, one toast) and leave a project that is named and unbound; a deadline is carried as
//! the time left and counts from the new copy's clock.
use crate::*;
use dkrt_sdk::logk::PROJECT_IGNORED;
use dkrt_svc_project::dkp::Ignore;
use dkrt_svc_project::*;

const DROPPED: u32 = Ignore::CarryDropped as u32;

fn export(r: &Rig) -> Vec<u8> {
    let mut out = vec![0u8; CARRY_MAX];
    let n = r.p.export_state(&mut out);
    out.truncate(n);
    out
}

/// A new copy on the same fake, whose clock restarted at `now`: it replaces the service of the rig.
fn new_copy(r: &mut Rig, now: u32, bytes: Option<&[u8]>) {
    r.f().now = now;
    let fake = std::mem::replace(r.f(), Fake::new());
    *r.p = ProjectService::new(fake);
    r.p.import_state(bytes);
}

fn bound_5() -> (Rig, Vec<u8>) {
    let mut r = Rig::new();
    r.rec(5, b"PROJ", 0x55);
    r.f().store.insert(
        path(5, b"PROJ"),
        file_bytes(5, b"PROJ", 0x55, 4, &[(b"test/owner/k", b"kept")]),
    );
    r.load(5);
    assert_eq!(r.p.slot(), 5);
    let bytes = export(&r);
    (r, bytes)
}

#[test]
fn a_round_trip_of_a_bound_project_is_silent() {
    let (mut r, bytes) = bound_5();
    new_copy(&mut r, 1000, Some(&bytes));
    assert_eq!(r.p.slot(), 5);
    assert!(r.f().toasts.is_empty() && r.f().count(PROJECT_IGNORED) == 0);
}

#[test]
fn a_first_start_is_unbound_and_silent_and_dropped_state_is_one_toast_and_one_log_line() {
    let mut r = Rig::new();
    new_copy(&mut r, 1000, None);
    assert_eq!(r.p.slot(), -1);
    assert!(r.f().toasts.is_empty() && r.f().count(PROJECT_IGNORED) == 0);
    for bytes in [&[1u8, 2, 3][..], &[][..]] {
        let mut r = Rig::new();
        new_copy(&mut r, 1000, Some(bytes));
        assert_eq!(r.p.slot(), -1);
        assert_eq!(r.f().toasts, [DROPPED]);
        assert_eq!(r.f().count(PROJECT_IGNORED), 1);
        assert_eq!(r.f().last(PROJECT_IGNORED), [0x80, DROPPED, 0, 0, 0]);
    }
}

// Offsets in the carried bytes: tag 0, slot 1..5, deadline 5..9, the pairs (known, start read, image) 9..28, has_file 28, device 29..31, file slot 31, name length 32, path length 65, path 66..
#[test]
fn a_field_that_a_file_check_refuses_drops_the_state_without_a_panic() {
    let (mut r, bytes) = bound_5();
    assert_eq!(bytes[28], 1, "the project has a file");
    let image = bytes.windows(4).position(|w| w == b"DKPJ").unwrap();
    let cases: [(&str, Vec<(usize, u8)>); 9] = [
        ("name length 17", vec![(32, 17)]),
        ("name length 255", vec![(32, 255)]),
        ("file slot 200", vec![(31, 200)]),
        ("bound slot 200", vec![(4, 200)]),
        ("another device", vec![(30, 0x99)]),
        ("path byte below 0x20", vec![(65, 1), (66, 1)]),
        ("path byte above 0x7e", vec![(65, 1), (66, 0xff)]),
        ("path length over the bytes", vec![(65, 255)]),
        ("image that is no image", vec![(image, 0)]),
    ];
    for (what, edits) in cases {
        let mut b = bytes.clone();
        for (at, v) in edits {
            b[at] = v;
        }
        r.f().toasts.clear();
        new_copy(&mut r, 1000, Some(&b));
        assert_eq!(r.p.slot(), -1, "{what}");
        assert_eq!(r.f().toasts, [DROPPED], "{what}");
    }
}

#[test]
fn bytes_changed_or_cut_anywhere_never_panic() {
    let (mut r, bytes) = bound_5();
    for at in (0..bytes.len()).step_by(3) {
        for v in [0u8, 0x7f, 0xff] {
            let mut b = bytes.clone();
            b[at] = v;
            new_copy(&mut r, 1000, Some(&b));
        }
    }
    for len in (0..bytes.len()).step_by(97) {
        new_copy(&mut r, 1000, Some(&bytes[..len]));
        assert_eq!(r.p.slot(), -1, "cut at {len}");
    }
}

#[test]
fn the_retry_of_a_failed_load_counts_from_the_new_copys_clock() {
    let (mut r, _) = failed_load_of_5();
    let bytes = export(&r);
    new_copy(&mut r, 5, Some(&bytes));
    assert!(
        r.f().toasts.len() == 1 && r.f().count(PROJECT_IGNORED) == 1,
        "only the refused load"
    );
    // the new copy lists the folder once for the data bit: that is done before the retry is looked at
    r.settle();
    // the old deadline (31000) is far past the new clock (5): the retry waits for the 30 s that were left
    r.f().refuse_list = 1;
    r.f().now = 5 + 29_000;
    r.p.pass();
    assert_eq!(r.f().refuse_list, 1, "29 seconds: not asked");
    r.f().now = 5 + 30_000;
    for _ in 0..3 {
        r.p.pass();
    }
    assert_eq!(r.f().refuse_list, 0, "30 seconds: the store was asked");
}

#[test]
fn the_wait_of_the_restore_counts_from_the_new_copys_clock() {
    let mut r = Rig::new();
    r.rec(7, b"SONG", 0x77);
    r.f().store.insert(
        path(7, b"SONG"),
        file_with_modules(7, b"SONG", 0x77, 2, &[(b"a/x", 1)]),
    );
    r.f().card("machine", "a/x");
    r.f().playing = true;
    r.hook_slot(7);
    for _ in 0..6 {
        r.pass();
    }
    let bytes = export(&r);
    r.f().playing = false;
    r.f().hook_record().put_back(r.fr(), &Pending::new());
    new_copy(&mut r, 3, Some(&bytes));
    let asked = r.f().live_loads.len();
    for _ in 0..6 {
        r.p.pass();
    }
    assert_eq!(
        r.f().live_loads.len(),
        asked,
        "the wait is not over at the new clock"
    );
    r.f().now = 3 + PLAY_WAIT_MS + 1;
    for _ in 0..6 {
        r.p.pass();
    }
    assert!(
        r.f().live_loads.len() > asked,
        "asked again when the time left is over"
    );
}

/// The bytes of a reload (layout version 8) of project 5 "PROJ" bound to its file, no unsaved change, a restore that is idle, and a hooks' record that holds a setter call, a
/// save, a clear of slot 2 and 5 and a paste over slot 127. Fixed: a change of any of them is a change of the layout and of `CARRY_VERSION`.
/// Fields in order: the bound project (tag 1, slot 5, deadline 0, the pair the image belongs to: known, slot 5, stamp 0x55, no start read, the image's pair (slot 5, stamp 0x55), a file of device 0x1234, slot 5, name "PROJ", stamp 0x55, counter 4, used 75, its crc, its path, clean, epoch 1), the image, the restore, the deferred flag and the hooks' record (with the three stamps, the save that started and the two names).
const CARRIED_BEFORE_IMAGE: &str = "01000000050000000001000000050000005500010000000500000055011234050450524f4a00000000000000000000000000000055000000040000004b208f88811570726f6a656374732f3030362d50524f4a2e646b700000000000000000000000000000000000000000000000000000000000000000000000000000000001";
/// The used bytes of the image (the rest of its `dkp::AREA` bytes is zero): a project file of slot 5 holding `test/owner` `k` = `kept`.
const CARRIED_IMAGE: &str = "444b504a00011234050450524f4a00000000000000000000000000000055000000040000004b208f888102001e0a746573742f6f776e65720c746573742f6f776e65722f6b00046b657074";
const CARRIED_AFTER_IMAGE: &str = "00000000000000000000000000000001000000050000000000000000000005000000010000000500000001240000000000000000000000000000000000000000000000000000000000008000000055000000550000000500000001000000550101010101010101010101010101010102020202020202020202020202020202";

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&s[at..at + 2], 16).unwrap())
        .collect()
}

fn carried_bytes() -> Vec<u8> {
    let mut bytes = unhex(CARRIED_BEFORE_IMAGE);
    let image = unhex(CARRIED_IMAGE);
    bytes.extend_from_slice(&image);
    bytes.resize(bytes.len() + dkrt_svc_project::dkp::AREA - image.len(), 0);
    bytes.extend_from_slice(&unhex(CARRIED_AFTER_IMAGE));
    bytes
}

fn carried_hooks() -> Pending {
    Pending {
        slot_val: 5,
        slot_flag: 1,
        save_slot: 5,
        save_flag: 1,
        clear: {
            let mut clear = [0u8; 16];
            clear[0] = 0x24;
            clear
        },
        paste: {
            let mut paste = [0u8; 16];
            paste[15] = 0x80;
            paste
        },
        slot_stamp: 0x55,
        save_stamp: 0x55,
        start_slot: 5,
        start_flag: 1,
        start_stamp: 0x55,
        save_name: [1; 16],
        start_name: [2; 16],
    }
}

#[test]
fn the_state_of_a_bound_project_encodes_to_the_fixed_bytes_of_layout_8() {
    assert_eq!(CARRY_VERSION, 8);
    let (mut r, _) = bound_5();
    r.f().hook_record().put_back(r.fr(), &carried_hooks());
    assert!(
        export(&r) == carried_bytes(),
        "the carried bytes differ from the fixed example"
    );
}

#[test]
fn the_fixed_bytes_of_layout_8_decode_to_the_bound_project_and_the_hooks_record() {
    let mut r = Rig::new();
    r.rec(5, b"PROJ", 0x55);
    new_copy(&mut r, 1000, Some(&carried_bytes()));
    assert_eq!((r.p.slot(), r.p.status(), r.p.epoch()), (5, ST_FILE, 1));
    assert_eq!(r.p.current().unwrap(), (5, n16(b"PROJ")));
    let mut value = [0u8; 8];
    assert_eq!(r.p.scope_get(OWNER, b"k", &mut value), 4);
    assert_eq!(&value[..4], b"kept");
    let got = r.fr().hook_record().read(r.fr());
    let want = carried_hooks();
    assert_eq!(
        (got.slot_val, got.slot_flag, got.save_slot, got.save_flag),
        (5, 1, 5, 1)
    );
    assert_eq!((got.clear, got.paste), (want.clear, want.paste));
    assert_eq!(
        (got.save_name, got.start_name),
        (want.save_name, want.start_name)
    );
    assert!(r.f().toasts.is_empty() && r.f().count(PROJECT_IGNORED) == 0);
}

/// A reload of the project service brings its consumers down and up with it (`runtime/core/lifecycle`, test `reloading_a_service_reloads_its_consumers_and_ends_with_the_same_live_set`),
/// so a part registers again in its own `init`. The registration is therefore not carried: the new copy holds none until then.
#[test]
fn a_new_copy_holds_no_part_until_its_service_registers_again() {
    let (mut r, bytes) = bound_5();
    assert_eq!(r.p.part_register(3, crate::record_part::callback()), 0);
    new_copy(&mut r, 1000, Some(&bytes));
    assert_eq!(r.p.part_bytes(3).err(), Some(dkrt_sdk::E_NOT_FOUND));
    assert!(!r.p.busy(), "nothing is due to a part that is not there");
    assert_eq!(r.p.part_register(3, crate::record_part::callback()), 0);
    assert!(r.p.part_bytes(3).is_ok());
}
