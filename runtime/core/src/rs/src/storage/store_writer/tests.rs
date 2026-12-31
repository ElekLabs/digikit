use super::*;
use crate::test_lock::LOCK;

unsafe fn open_session(kind: u8, last: u32) {
    let u = up();
    u.kind = kind;
    u.owner = 3;
    u.last = last;
    TEST_NOW = last;
    write_volatile(addr_of_mut!(DKRT_SESSION_IDLE), 0);
    unlock();
}

#[test]
fn an_idle_session_expires_after_20_seconds_of_block_clock_and_not_before() {
    let _g = LOCK.lock_with_package();
    unsafe {
        open_session(SYSEX, 1000);
        TEST_NOW = 1000 + 20 * 1500 - 1;
        tick();
        assert!(is_open(), "19.999 s: still open");
        TEST_NOW = 1000 + 20 * 1500;
        tick();
        assert!(!is_open(), "20 s: aborted");
        open_session(SDK, 5);
        TEST_NOW = 5 + 20 * 1500;
        tick();
        assert!(!is_open(), "an SDK session expires too");
    }
}

#[test]
fn a_session_is_not_dropped_while_the_store_lock_is_held() {
    let _g = LOCK.lock_with_package();
    unsafe {
        open_session(SDK, 0);
        TEST_NOW = 100_000;
        assert!(try_lock());
        tick();
        assert!(is_open(), "a write is in progress: leave the session alone");
        unlock();
        tick();
        assert!(!is_open());
    }
}

#[test]
fn the_idle_knob_overrides_the_default() {
    let _g = LOCK.lock_with_package();
    unsafe {
        open_session(SYSEX, 0);
        write_volatile(addr_of_mut!(DKRT_SESSION_IDLE), 10);
        TEST_NOW = 10;
        tick();
        assert!(!is_open());
        write_volatile(addr_of_mut!(DKRT_SESSION_IDLE), 0);
    }
}

/// A fake card: sectors of `data` from sector 100; `fail_at` makes a read of that sector fail.
fn fake(data: &'static [u8], fail_at: Option<u32>) -> impl FnMut(u32, u32, *mut u8) -> i32 {
    move |sector, bytes, p| unsafe {
        if fail_at.map_or(false, |f| sector <= f && f < sector + bytes / 512) {
            return 1;
        }
        let off = (sector - 100) as usize * 512;
        for i in 0..bytes as usize {
            *p.add(i) = *data.get(off + i).unwrap_or(&0);
        }
        0
    }
}

#[test]
fn the_readback_accepts_the_card_bytes_and_refuses_a_flipped_bit_or_a_failed_read() {
    static GOOD: [u8; 100_000] = {
        let mut a = [0u8; 100_000];
        let mut i = 0;
        while i < a.len() {
            a[i] = (i * 7 + 3) as u8;
            i += 1;
        }
        a
    };
    static BAD: [u8; 100_000] = {
        let mut a = GOOD;
        a[99_999] ^= 1; // the last byte, in the partial last sector
        a
    };
    static BAD_MID: [u8; 100_000] = {
        let mut a = GOOD;
        a[40_000] ^= 0x80; // in the second piece of a 32 KiB read-back
        a
    };
    #[repr(C, align(16))]
    struct Buf([u8; 32768]);
    let mut buf = Buf([0; 32768]);
    let want = hash32::slot(unsafe {
        let mut h = Hash32::new();
        h.update(GOOD.as_ptr(), GOOD.len() as u32);
        h.finish()
    });
    unsafe {
        let p = buf.0.as_mut_ptr();
        for cap in [32768usize, 16384, 512] {
            assert_eq!(
                readback(fake(&GOOD, None), 100, GOOD.len() as u32, p, cap, &want),
                OK,
                "cap {cap}"
            );
        }
        assert_eq!(
            readback(fake(&BAD, None), 100, GOOD.len() as u32, p, 32768, &want),
            E_HASH
        );
        assert_eq!(
            readback(
                fake(&BAD_MID, None),
                100,
                GOOD.len() as u32,
                p,
                16384,
                &want
            ),
            E_HASH
        );
        assert_eq!(
            readback(
                fake(&GOOD, Some(150)),
                100,
                GOOD.len() as u32,
                p,
                32768,
                &want
            ),
            E_READ
        );
        // a size in whole sectors, and one byte
        let w1 = hash32::slot({
            let mut h = Hash32::new();
            h.update(GOOD.as_ptr(), 1);
            h.finish()
        });
        assert_eq!(readback(fake(&GOOD, None), 100, 1, p, 32768, &w1), OK);
        assert_eq!(readback(fake(&GOOD, None), 100, 1, p, 32768, &want), E_HASH);
        // two buffers (the hash of one piece overlaps the read of the next): the same slot, the same refusals, a bad read still returns
        assert_eq!(
            readback_hash(fake(&GOOD, None), 100, GOOD.len() as u32, p, 16384, true),
            Ok(want)
        );
        assert_eq!(
            readback_hash(fake(&GOOD, None), 100, GOOD.len() as u32, p, 512, true),
            Ok(want)
        );
        assert_ne!(
            readback_hash(fake(&BAD_MID, None), 100, GOOD.len() as u32, p, 16384, true),
            Ok(want)
        );
        assert_eq!(
            readback_hash(
                fake(&GOOD, Some(150)),
                100,
                GOOD.len() as u32,
                p,
                16384,
                true
            ),
            Err(E_READ)
        );
    }
}

fn file_entry(path: &str, first: u32, size: u32) -> [u8; store::ENTRY] {
    let mut ent = [0u8; store::ENTRY];
    let mut p = [0u8; 160];
    p[..path.len()].copy_from_slice(path.as_bytes());
    let e = Entry {
        first,
        size,
        kind: KIND_FILE,
        sha: [first as u8; 32],
    };
    unsafe { store::encode_entry(p.as_ptr(), &e, ent.as_mut_ptr()) };
    ent
}

fn put(path: &str, first: u32, size: u32, owner: u8) {
    let p = pf();
    p.ent[p.n] = file_entry(path, first, size);
    p.owner[p.n] = owner;
    p.n += 1;
}

fn cpath(s: &str) -> [u8; 32] {
    let mut b = [0u8; 32];
    b[..s.len()].copy_from_slice(s.as_bytes());
    b
}

#[test]
fn pending_files_keep_their_extents_out_and_count_for_their_owner() {
    let _g = LOCK.lock_with_package();
    unsafe {
        pend_clear();
        put("samples/a", 500, 1024, 3);
        put("samples/b", 600, 512, 4);
        put("samples/c", 700, 0, 3); // no data: no extent
        assert_eq!((pend_count(3), pend_count(4), pend_count(9)), (2, 1, 0));
        assert_eq!(pf().sectors(), 3);
        assert_eq!(pf().bytes(), 1536);
        let mut ex = [(0, 0); EXTRA_MAX];
        ex[0] = (900, 4);
        let n = pend_extents(&mut ex, 1);
        let got = &ex[..n];
        assert_eq!(
            got,
            &[(900, 4), (500, 2), (600, 1)],
            "the file without data has no extent"
        );
        // a path is found by `pend_remove_path` and its slot closes
        let p = cpath("samples/b");
        assert!(pend_remove_path(p.as_ptr()));
        assert!(!pend_remove_path(p.as_ptr()));
        assert_eq!((pf().n, pend_count(4)), (2, 0));
        pend_clear();
        assert_eq!(pf().n, 0);
    }
}

#[test]
fn a_pending_replace_takes_the_slot_of_its_path() {
    let _g = LOCK.lock_with_package();
    unsafe {
        pend_clear();
        TEST_NOW = 10;
        assert_eq!(pend_add(3, 7, &file_entry("samples/a", 500, 512)), OK);
        assert_eq!(pend_add(3, 7, &file_entry("samples/b", 600, 512)), OK);
        assert_eq!(pend_add(3, 8, &file_entry("samples/a", 800, 1024)), OK);
        assert_eq!(pf().n, 2);
        let a = store::entry_of(pf().ent[1].as_ptr());
        assert_eq!(
            (a.first, a.size),
            (800, 1024),
            "the new file of the path is the pending one"
        );
        assert_eq!((pf().job, pf().last), (8, 10));
        pend_clear();
    }
}

#[test]
fn pending_files_are_due_when_the_owner_is_idle_for_a_second_or_its_job_ends_and_never_dropped_by_the_session_idle(
) {
    let _g = LOCK.lock_with_package();
    unsafe {
        pend_clear();
        put("samples/a", 500, 512, 3);
        let p = pf();
        p.last = 100;
        p.job = 7;
        p.posted = false;
        p.retrying = false;
        assert!(
            !pend_due(p, 100 + PENDING_IDLE - 1),
            "999 ms after the last call"
        );
        assert!(pend_due(p, 100 + PENDING_IDLE), "1 s");
        // the job ends: due at once
        end_job(9);
        assert!(!pend_due(pf(), 101), "another job");
        end_job(7);
        assert!(pend_due(pf(), 101));
        // an error waits before the next try; a posted job is not posted twice
        pf().retrying = true;
        pf().retry_at = 5000;
        assert!(!pend_due(pf(), 4999) && pend_due(pf(), 5000));
        pf().posted = true;
        assert!(!pend_due(pf(), 9999));
        pf().posted = false;
        // the 20 s idle drop of a write session leaves the pending files alone
        open_session(SDK, 0);
        TEST_NOW = 100_000;
        tick();
        assert!(!is_open());
        assert_eq!(pf().n, 1);
        pend_clear();
        pf().retrying = false;
    }
}

#[test]
fn a_module_that_goes_gets_its_pending_files_flushed() {
    let _g = LOCK.lock_with_package();
    unsafe {
        pend_clear();
        put("samples/a", 500, 512, 3);
        pf().last = 0;
        retire(4);
        assert!(!pf().flush, "another module's");
        retire(3);
        assert!(pf().flush);
        pend_clear();
        assert!(!pf().flush);
    }
}

#[test]
fn a_deferred_create_commits_first_only_at_the_limits() {
    assert!(
        !room_needed(0, 0, 100 * 1024 * 1024),
        "nothing pending: nothing to commit, whatever the size"
    );
    assert!(!room_needed(15, 1000, 1000));
    assert!(room_needed(16, 0, 1), "16 files pending");
    assert!(
        !room_needed(3, PENDING_BYTES_MAX - 10, 10),
        "exactly 16 MiB is allowed"
    );
    assert!(
        room_needed(3, PENDING_BYTES_MAX - 10, 11),
        "this file would pass 16 MiB"
    );
}

#[test]
fn free_bytes_leaves_room_for_the_pending_entries_and_their_data() {
    let _g = LOCK.lock_with_package();
    unsafe {
        pend_clear();
        crate::store::TEST_LAYOUT.with(|c| {
            c.set(Some(Layout {
                first: 100,
                sectors: 100_000,
            }))
        });
        let h = Hdr {
            count: 0,
            table_sectors: 0,
            table_first: 0,
            table_crc: 0,
            seq: 1,
            used: 1,
            area: 100_000,
        };
        let none = free_bytes(&h);
        put("samples/a", 500, 1024, 3); // 2 sectors of data, one more table entry
        put("samples/b", 600, 512, 3);
        let two = free_bytes(&h);
        let room = |n: u32| store::table_sectors(n);
        let drop = (3 + room(3) - room(1)) as u64 * 512; // data sectors and the table's growth
        assert_eq!(none as u64 - two as u64, drop);
        pend_clear();
        crate::store::TEST_LAYOUT.with(|c| c.set(None));
    }
}

#[test]
fn a_pending_path_is_found_without_being_removed() {
    let _g = LOCK.lock_with_package();
    unsafe {
        pend_clear();
        put("samples/a", 500, 512, 3);
        let p = cpath("samples/a");
        assert!(pend_has_path(p.as_ptr()));
        assert_eq!(
            pf().n,
            1,
            "looking does not drop it (delete drops only after its checks)"
        );
        assert!(pend_remove_path(p.as_ptr()));
        assert!(!pend_has_path(p.as_ptr()));
        pend_clear();
    }
}

#[test]
fn a_stale_or_foreign_handle_is_refused() {
    let _g = LOCK.lock_with_package();
    unsafe {
        open_session(SDK, 0);
        up().handle = 7;
        assert_eq!(abort(SDK, 4, 7), E_STATE, "another module's handle");
        assert_eq!(abort(SDK, 3, 8), E_STATE, "a stale handle");
        assert!(is_open());
        assert_eq!(abort(SDK, 3, 7), OK);
        assert_eq!(abort(SDK, 3, 7), E_STATE, "a closed handle");
    }
}

#[test]
fn a_write_and_a_close_with_a_stale_or_foreign_handle_are_refused_and_leave_the_session_open() {
    let _g = LOCK.lock_with_package();
    unsafe {
        open_session(SDK, 0);
        up().handle = 7;
        // the refusal comes before any buffer or card is touched
        let b = Bufs {
            tin: core::ptr::null_mut(),
            tout: core::ptr::null_mut(),
            scr: core::ptr::null_mut(),
            rb: core::ptr::null_mut(),
            rb_cap: 0,
        };
        let mut data = [0u8; 512];
        assert_eq!(
            write(&b, SDK, 4, 7, 0, data.as_mut_ptr(), 512, false),
            E_STATE,
            "another module's handle"
        );
        assert_eq!(
            write(&b, SDK, 3, 8, 0, data.as_mut_ptr(), 512, false),
            E_STATE,
            "a stale handle"
        );
        assert_eq!(
            close(&b, SDK, 4, 7, core::ptr::null_mut()),
            E_STATE,
            "another module's handle"
        );
        assert_eq!(
            close(&b, SDK, 3, 8, core::ptr::null_mut()),
            E_STATE,
            "a stale handle"
        );
        assert!(is_open(), "the refusals leave the session open");
        assert_eq!(abort(SDK, 3, 7), OK);
        assert_eq!(
            close(&b, SDK, 3, 7, core::ptr::null_mut()),
            E_STATE,
            "a closed handle"
        );
    }
}
