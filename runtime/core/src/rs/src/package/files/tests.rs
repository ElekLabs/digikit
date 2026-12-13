use super::*;
use crate::fake_platform::FakePlatform;
use crate::test_lock::LOCK;
use dkrt_abi::profiles;
use dkrt_abi::storage::{HASH_ELEKTRON32 as FAKE_K32, HASH_NONE as FAKE_NONE};
use std::vec::Vec;

const H: [u8; 32] = [7; 32];

unsafe fn reset() {
    *addr_of_mut!(JOBS) = Broker::new();
    INFO_ROWS = [INFO; OWNERS];
    READY = [0; OWNERS];
    INIT_SCOPE = usize::MAX;
    TICKING = false;
    SCHED_ERROR = 0;
    LISTINGS = [null_mut(); MAX_LISTINGS];
    TEST_LIVE = 0;
    TEST_NOMEM = false;
    TEST_CAP = usize::MAX;
}
/// A module record with a listing client, as `client` gives it in `init`.
unsafe fn attach(owner: usize) -> u32 {
    init_begin(owner);
    let h = locked(|jobs| jobs.attach(owner).unwrap());
    INFO_ROWS[owner].handle = h.id();
    ready(owner);
    h.id()
}
unsafe fn start(p: &FakePlatform, client: u32, root: u32, path: &[u8]) -> i32 {
    let mut z = [0u8; PATH_BYTES];
    z[..path.len()].copy_from_slice(path);
    list_with(p, client, root, z.as_ptr(), None, null_mut())
}
/// Tick and poll until the listing ends; the rows in order.
unsafe fn rows(p: &FakePlatform, client: u32, ticket: i32) -> Vec<FileEntry> {
    let mut out = Vec::new();
    for _ in 0..1000 {
        tick_with(p);
        loop {
            let mut e = FileEntry::empty();
            match poll_with(p, client, ticket as u32, addr_of_mut!(e) as *mut u8, 304) {
                1 => out.push(e),
                2 => return out,
                0 => break,
                n => panic!("poll gave {n}"),
            }
        }
    }
    panic!("the listing did not end")
}
fn row(
    path: &[u8],
    kind: u32,
    flags: u32,
    size: u32,
    hash_kind: u32,
    hash: [u8; 32],
) -> FileEntry {
    let mut r = FileEntry::empty();
    r.path[..path.len()].copy_from_slice(path);
    r.kind = kind;
    r.flags = flags;
    r.size_bytes = size;
    r.hash_kind = hash_kind;
    r.hash = hash;
    r
}
fn fixture(profile: dkrt_abi::platform::DeviceProfile) -> FakePlatform {
    let f = FakePlatform::new(profile);
    f.storage.add_dir(SAMPLES, b"KICKS");
    f.storage
        .add_file(SAMPLES, b"KICKS/K1", b"0123456789", FAKE_K32, H);
    f.storage
        .add_file(SAMPLES, b"KICKS/K2", &[9u8; 100], FAKE_NONE, [0; 32]);
    f.storage.add_dir(SAMPLES, b"KICKS/SUB");
    f.storage.add_dir(STORE, b"modules");
    f.storage
        .add_file(STORE, b"modules/a.dkm", b"abc", FAKE_K32, H);
    f
}
fn kicks() -> Vec<FileEntry> {
    std::vec![
        row(
            b"KICKS/K1",
            FILE,
            SIZE_VALID | HASH_VALID,
            10,
            HASH_ELEKTRON32,
            H
        ),
        row(b"KICKS/K2", FILE, SIZE_VALID, 100, HASH_NONE, [0; 32]),
        row(b"KICKS/SUB", DIRECTORY, 0, 0, HASH_NONE, [0; 32]),
    ]
}
fn modules() -> Vec<FileEntry> {
    std::vec![row(
        b"modules/a.dkm",
        FILE,
        SIZE_VALID | HASH_VALID,
        3,
        HASH_ELEKTRON32,
        H
    )]
}

#[test]
fn a_store_dir_and_a_samples_dir_list_the_content_of_the_provider() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        for profile in [profiles::DN2, profiles::DT2] {
            reset();
            let f = fixture(profile);
            let h = attach(0);
            let t = start(&f, h, SAMPLES, b"KICKS");
            assert!(t > 0);
            assert_eq!(rows(&f, h, t), kicks(), "{profile:?}");
            let t = start(&f, h, STORE, b"modules");
            assert!(t > 0);
            assert_eq!(rows(&f, h, t), modules(), "{profile:?}");
            assert_eq!(TEST_LIVE, 0, "the end frees the block");
        }
    }
}

/// A service file is a record after the modules: it opens the client through `dk_files_open` in its `init` only, lists as a module does, and its client and listing go with the record.
#[test]
fn a_service_record_opens_the_listing_client_in_init_only_and_lists_and_retires() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        let f = fixture(profiles::DN2);
        let rec = dkrt_abi::PROVIDER_BASE + 1;
        let ctx = crate::package::entry::bind(rec) as *mut u8;
        crate::dlog::set_source_for_test(rec as u8 + 1);
        let mut out: *mut u8 = null_mut();
        assert_eq!(
            crate::package::entry::dk_files_open(ctx, &mut out),
            E_NOT_FOUND,
            "not before the scope of its init"
        );
        init_begin(rec);
        assert!(in_init(rec));
        assert_eq!(crate::package::entry::dk_files_open(ctx, &mut out), OK);
        let h = crate::package::entry::client(out);
        assert!(h > 0);
        ready(rec);
        assert!(!in_init(rec));
        let mut again: *mut u8 = null_mut();
        assert_eq!(
            crate::package::entry::dk_files_open(ctx, &mut again),
            E_NOT_FOUND,
            "not after its init"
        );
        let t = start(&f, h, STORE, b"modules");
        assert!(t > 0);
        assert_eq!(rows(&f, h, t), modules());
        // a listing that is open when the record goes away is freed with it, and the handle is dead
        let t = start(&f, h, SAMPLES, b"KICKS");
        assert!(t > 0);
        assert_eq!(TEST_LIVE, 1);
        assert!(retire(rec));
        assert_eq!(TEST_LIVE, 0);
        assert_eq!(READY[rec], 0);
        let mut e = FileEntry::empty();
        assert!(poll_with(&f, h, t as u32, addr_of_mut!(e) as *mut u8, 304) < 0);
        crate::dlog::set_source_for_test(0);
        crate::package::entry::unbind(rec);
    }
}

#[test]
fn a_provider_that_pends_still_completes_with_the_same_rows() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        let f = fixture(profiles::ALL[0]);
        f.storage.pending_every.set(1);
        let h = attach(0);
        let t = start(&f, h, SAMPLES, b"KICKS");
        assert_eq!(rows(&f, h, t), kicks());
        assert_eq!(TEST_LIVE, 0);
    }
}

#[test]
fn two_listings_run_at_once_and_a_third_is_busy_until_one_ends() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        let f = fixture(profiles::DN2);
        let (h0, h1, h2) = (attach(0), attach(1), attach(2));
        let t0 = start(&f, h0, SAMPLES, b"KICKS");
        let t1 = start(&f, h1, STORE, b"modules");
        assert!(t0 > 0 && t1 > 0);
        assert_eq!(start(&f, h2, SAMPLES, b"KICKS"), E_BUSY);
        assert_eq!(TEST_LIVE, 2);
        assert_eq!(rows(&f, h0, t0), kicks());
        assert_eq!(TEST_LIVE, 1);
        let t2 = start(&f, h2, SAMPLES, b"KICKS");
        assert!(t2 > 0);
        assert_eq!(rows(&f, h1, t1), modules());
        assert_eq!(rows(&f, h2, t2), kicks());
        assert_eq!(TEST_LIVE, 0);
    }
}

#[test]
fn cancel_and_a_new_request_free_the_block_and_no_memory_is_an_error() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        let f = fixture(profiles::DN2);
        let h = attach(0);
        let t = start(&f, h, SAMPLES, b"KICKS");
        assert_eq!(TEST_LIVE, 1);
        assert_eq!(cancel(h, t as u32), OK);
        assert_eq!(TEST_LIVE, 0);
        assert_eq!(cancel(h, t as u32), E_NOT_FOUND);
        // a second request of the client replaces the first
        let first = start(&f, h, SAMPLES, b"KICKS");
        let second = start(&f, h, STORE, b"modules");
        assert_eq!(TEST_LIVE, 1);
        let mut e = FileEntry::empty();
        assert_eq!(
            poll(h, first as u32, addr_of_mut!(e) as *mut u8, 304),
            E_NOT_FOUND
        );
        assert_eq!(rows(&f, h, second), modules());
        assert_eq!(TEST_LIVE, 0);
        // no block: E_NOMEM, and no request was made
        TEST_NOMEM = true;
        assert_eq!(start(&f, h, SAMPLES, b"KICKS"), E_NOMEM);
        TEST_NOMEM = false;
        assert_eq!(TEST_LIVE, 0);
    }
}

#[test]
fn a_client_replaces_its_own_request_when_the_arena_holds_one_block() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        let f = fixture(profiles::DN2);
        let h = attach(0);
        TEST_CAP = 1;
        let first = start(&f, h, SAMPLES, b"KICKS");
        assert!(first > 0);
        let second = start(&f, h, STORE, b"modules");
        assert!(second > 0);
        assert_eq!(TEST_LIVE, 1);
        let mut e = FileEntry::empty();
        assert_eq!(
            poll(h, first as u32, addr_of_mut!(e) as *mut u8, 304),
            E_NOT_FOUND
        );
        assert_eq!(rows(&f, h, second), modules());
        assert_eq!(TEST_LIVE, 0);
    }
}

#[test]
fn a_listing_nobody_polls_for_10_s_is_freed_and_its_poll_gives_e_lost() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        let f = fixture(profiles::DN2);
        let h = attach(0);
        f.clock.set(Some(1000));
        let t = start(&f, h, SAMPLES, b"KICKS");
        assert!(t > 0);
        tick_with(&f); // a row waits for the consumer
                       // a poll restarts the 10 s
        f.clock.set(Some(1000 + EXPIRE_BLOCKS - 1000));
        let mut e = FileEntry::empty();
        assert_eq!(
            poll_with(&f, h, t as u32, addr_of_mut!(e) as *mut u8, 304),
            1
        );
        tick_with(&f);
        f.clock
            .set(Some(1000 + EXPIRE_BLOCKS - 1000 + EXPIRE_BLOCKS - 1));
        tick_with(&f);
        assert_eq!(TEST_LIVE, 1, "not yet 10 s without a poll");
        f.clock
            .set(Some(1000 + EXPIRE_BLOCKS - 1000 + EXPIRE_BLOCKS));
        tick_with(&f);
        assert_eq!(TEST_LIVE, 0);
        assert_eq!(
            poll_with(&f, h, t as u32, addr_of_mut!(e) as *mut u8, 304),
            E_LOST
        );
        assert_eq!(
            poll_with(&f, h, t as u32, addr_of_mut!(e) as *mut u8, 304),
            E_LOST
        );
        assert_eq!(cancel(h, t as u32), OK);
        assert_eq!(
            poll_with(&f, h, t as u32, addr_of_mut!(e) as *mut u8, 304),
            E_NOT_FOUND
        );
        // a new request works again
        let t = start(&f, h, STORE, b"modules");
        assert!(t > 0);
        assert_eq!(rows(&f, h, t), modules());
    }
}

#[test]
fn a_failed_open_ends_the_request_with_the_error_and_frees_the_block() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        let f = fixture(profiles::DN2);
        let h = attach(0);
        let t = start(&f, h, SAMPLES, b"NOPE");
        assert!(t > 0);
        tick_with(&f);
        let mut e = FileEntry::empty();
        assert_eq!(
            poll(h, t as u32, addr_of_mut!(e) as *mut u8, 304),
            E_NOT_FOUND
        );
        assert_eq!(TEST_LIVE, 0);
    }
}

#[test]
fn retire_frees_the_listing_now_or_at_the_next_tick_when_a_step_uses_it() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        let f = fixture(profiles::DN2);
        let h = attach(0);
        let t = start(&f, h, SAMPLES, b"KICKS");
        assert!(t > 0);
        tick_with(&f);
        assert_eq!(TEST_LIVE, 1);
        retire(0);
        assert_eq!(TEST_LIVE, 0);
        // a step is running when the module retires: the block stays, marked, and the next tick frees it
        let h = attach(0);
        assert!(start(&f, h, SAMPLES, b"KICKS") > 0);
        let at = LISTINGS.iter().position(|l| !l.is_null()).unwrap();
        (*LISTINGS[at]).busy = true;
        retire(0);
        assert_eq!(TEST_LIVE, 1);
        assert!((*LISTINGS[at]).dead);
        (*LISTINGS[at]).busy = false;
        tick_with(&f);
        assert_eq!(TEST_LIVE, 0);
    }
}
