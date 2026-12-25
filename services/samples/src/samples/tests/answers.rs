//! When the owner says that an answer a page may wait for has changed (`Samples::take_answer_changed`): once for a window that ends and for an entry's status that changes, never
//! for a job that no page waits for, and never twice.
use super::*;
use crate::pool::table::{pool_add, pool_info, pool_set};
use dkrt_sdk::sample_tracks::{FileId, READY};

impl Store {
    fn changed(&mut self) -> bool {
        self.s.take_answer_changed(&self.core)
    }

    /// `passes` UI passes with nothing to report.
    fn quiet(&mut self, passes: u32) {
        for pass in 0..passes {
            self.tick(1);
            assert!(!self.changed(), "pass {pass}: nothing changed");
        }
    }

    /// UI passes and job passes until both have nothing left to do; how many passes reported a change.
    fn reports(&mut self, passes: u32) -> u32 {
        (0..passes)
            .map(|_| {
                self.tick(1);
                self.pump();
                u32::from(self.changed())
            })
            .sum()
    }
}

/// A store with loaded entries, whose own changes are taken.
fn settled(files: &[(&str, u32, u32)]) -> Store {
    let mut f = store(files);
    // the loads of `store` ran on the rig, before this owner; what they left in the table is taken here
    f.tick(2);
    f.changed();
    f
}

#[test]
fn a_pending_window_reports_nothing_and_its_end_reports_once() {
    let mut f = settled(&[("a.nat", 40000, 2)]);
    let token = f.tokens[0];
    assert_eq!(f.window(0, token, 0, 40000, 95).0, 0);
    assert!(!f.changed(), "pending");
    f.pump();
    assert!(!f.changed(), "a step of the job is not an answer");
    assert_eq!(f.reports(50), 1, "Ready");
    assert_eq!(f.window(0, token, 0, 40000, 95).0, 95);
    f.quiet(20);
}

#[test]
fn a_window_that_fails_reports_once_and_asking_again_does_not() {
    let mut f = settled(&[("a.nat", 40000, 2)]);
    let token = f.tokens[0];
    HOST.with(|h| h.borrow_mut().fail_from_sector = Some(100));
    assert_eq!(f.window(0, token, 0, 40000, 95).0, 0);
    assert_eq!(f.reports(50), 1, "Failed");
    assert_eq!(f.window(0, token, 0, 40000, 95).0, dkrt_sdk::E_READ);
    f.quiet(20);
}

#[test]
fn a_superseded_window_reports_nothing_and_the_newer_one_once() {
    let mut f = settled(&[("a.nat", 40000, 2)]);
    let token = f.tokens[0];
    assert_eq!(f.window(0, token, 0, 40000, 95).0, 0);
    f.pump();
    assert_eq!(f.window(0, token, 1000, 5000, 95).0, 0);
    f.pump(); // the old job ends, and the newer one starts
    assert!(!f.changed(), "no page waits for the old window");
    assert_eq!(f.reports(50), 1);
}

#[test]
fn the_window_of_a_module_that_left_reports_nothing() {
    let mut f = settled(&[("a.nat", 40000, 2)]);
    assert_eq!(f.window(0, f.tokens[0], 0, 40000, 95).0, 0);
    f.pump();
    Provider::detach(&mut *f.s, &f.core, dkrt_abi::provider::ConsumerId::new(5));
    assert_eq!(f.reports(50), 0);
}

/// An overview goes to the client's overview, not to a window: the page's next `peaks` answers.
#[test]
fn an_overview_that_is_counted_reports_once() {
    let mut f = settled(&[("a.nat", 20000, 2), ("b.nat", 700, 1)]);
    assert_eq!(f.overview(0, f.tokens[0]).0, dkrt_sdk::E_CHANGED);
    assert!(!f.changed(), "pending");
    assert_eq!(f.reports(50), 1);
    assert!(f.overview(0, f.tokens[0]).0 > 0);
    f.quiet(20);
}

/// A page asks for its overview on every draw, so a failed one is kept: it is reported once, and the calls after it hear the error and start nothing.
#[test]
fn an_overview_that_fails_reports_once_and_asking_again_starts_no_job() {
    let mut f = settled(&[("a.nat", 20000, 2), ("b.nat", 700, 1)]);
    HOST.with(|h| h.borrow_mut().fail_from_sector = Some(1));
    assert_eq!(f.overview(0, f.tokens[0]).0, dkrt_sdk::E_CHANGED);
    assert_eq!(f.reports(50), 1);
    assert_eq!(f.overview(0, f.tokens[0]).0, dkrt_sdk::E_READ);
    assert_eq!(f.core.jobs_queued(), 0);
    f.quiet(20);
}

/// The file was replaced: its overview fails until the entry is loaded again, which has a token of its own.
#[test]
fn a_replaced_file_gets_its_overview_when_the_entry_is_loaded_again() {
    let mut f = settled(&[("a.nat", 20000, 2), ("b.nat", 700, 1)]);
    let old = f.tokens[0];
    HOST.with(|h| h.borrow_mut().hash = 1);
    assert_eq!(f.overview(0, old).0, dkrt_sdk::E_CHANGED);
    assert_eq!(f.reports(50), 1);
    assert_eq!(f.overview(0, old).0, dkrt_sdk::E_CHANGED);
    assert_eq!(f.core.jobs_queued(), 0, "not counted again");
    let path = b"a.nat\0";
    assert_eq!(
        // SAFETY: NUL-terminated
        unsafe { pool_set(f.s.table, &f.core, f.handle, 0, path.as_ptr()) },
        0
    );
    f.tick(400);
    let mut info = [0u8; 16];
    assert_eq!(
        // SAFETY: 16 bytes
        unsafe { pool_info(f.s.table, &f.core, f.handle, 0, info.as_mut_ptr()) },
        0
    );
    let new = u32::from_be_bytes([info[12], info[13], info[14], info[15]]);
    assert_ne!(new, old);
    f.until_overview(0, new);
}

#[test]
fn a_busy_store_is_no_answer_and_the_next_ask_counts_the_overview() {
    let mut f = settled(&[("a.nat", 20000, 2), ("b.nat", 700, 1)]);
    HOST.with(|h| h.borrow_mut().busy_reads = u32::MAX);
    assert_eq!(f.overview(0, f.tokens[0]).0, dkrt_sdk::E_CHANGED);
    assert_eq!(f.reports(crate::peak_windows::BUSY_STEPS_MAX + 50), 0);
    assert_eq!(f.core.jobs_queued(), 0, "the job ended");
    HOST.with(|h| h.borrow_mut().busy_reads = 0);
    f.until_overview(0, f.tokens[0]);
}

/// The next module of the slot does not hear what the last one could not read.
#[test]
fn a_failed_overview_is_forgotten_with_its_module() {
    let mut f = settled(&[("a.nat", 20000, 2), ("b.nat", 700, 1)]);
    HOST.with(|h| h.borrow_mut().fail_from_sector = Some(1));
    assert_eq!(f.overview(0, f.tokens[0]).0, dkrt_sdk::E_CHANGED);
    f.reports(50);
    Provider::detach(&mut *f.s, &f.core, dkrt_abi::provider::ConsumerId::new(5));
    assert!(!f.s.peaks.keeps_an_overview_failure());
}

#[test]
fn a_load_of_a_store_entry_reports_each_change_of_its_status() {
    let mut f = settled(&[("a.nat", 40000, 2)]);
    add_file("b.nat", 700, 1);
    let path = b"b.nat\0";
    // SAFETY: NUL-terminated
    assert_eq!(
        unsafe { pool_set(f.s.table, &f.core, f.handle, 1, path.as_ptr()) },
        0
    );
    f.tick(1);
    assert!(f.changed(), "LOADING");
    for _ in 0..400 {
        f.tick(1);
        if pool_status(f.s.table, &f.core, f.handle, 1) == READY {
            break;
        }
        assert!(!f.changed(), "no report while the status stays");
    }
    assert!(f.changed(), "READY");
    f.quiet(20);
}

unsafe extern "C" fn load_done(_: u32, _: *const FileId, _: *const u8, out: *mut Handle) -> i32 {
    *out = Handle {
        id: 1,
        token: 7,
        base_l: 0x1000,
        base_r: 0x2000,
        frames: 1000,
        rate: 48000,
        channels: 1,
    };
    0
}

unsafe extern "C" fn check_ok(_: *const Handle) -> i32 {
    0
}

unsafe extern "C" fn room() -> u32 {
    1 << 20
}

/// The card backing over a made-up adapter: the table takes the state of the tracks after each pass, and only a change of it is reported.
#[test]
fn a_card_entry_reports_when_the_tracks_publish_another_status() {
    let core = FakeCore::on_device(dkrt_abi::profiles::DT2.id);
    core.host.storage.add_file(
        dkrt_sdk::files::SAMPLES,
        b"SND/A",
        &native(1000, 1),
        0,
        [0; 32],
    );
    let t = table();
    PoolTable::reset(t, &core, true);
    let mut s = Box::new(samples(t));
    s.pool = Pool::new(Some(crate::pool::PoolFns {
        load: load_done,
        check: check_ok,
        free_frames: room,
        ..crate::pool::refusing()
    }));
    assert!(s.tracks.reserve(&core, t, 4, 1, 0x1000, 0x2000));
    s.tracks.ready(4);
    assert!(
        !s.take_answer_changed(&core),
        "an open client with no entry"
    );
    let path = b"SND/A\0";
    // SAFETY: NUL-terminated
    assert_eq!(unsafe { pool_add(t, &core, 1, path.as_ptr()) }, 0);
    let pass = |s: &mut Sut| {
        Ticker::<FakeCore>::tick(s, &core, tick_phase::EARLY);
        // SAFETY: the test's link writes are its own
        unsafe { core.link.borrow_mut().pump() };
        s.take_answer_changed(&core)
    };
    let mut reports = 0;
    for _ in 0..50 {
        reports += u32::from(pass(&mut s));
    }
    assert_eq!(pool_status(t, &core, 1, 0), READY);
    assert!(reports >= 1, "READY");
    for _ in 0..20 {
        assert!(!pass(&mut s), "nothing changed");
    }
    s.pool_lost(&core);
    assert!(s.take_answer_changed(&core), "the backing was lost");
    for _ in 0..20 {
        assert!(!pass(&mut s), "nothing changed");
    }
    DspPart::<FakeCore>::release(&mut *s, &core, 4);
    assert!(
        !s.take_answer_changed(&core),
        "no page of a module that left"
    );
}
