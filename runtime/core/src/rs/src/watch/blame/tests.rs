use super::*;
use crate::hooks::without_package;
use crate::watch::diag_link::DiagLink;
use crate::watch::reply::{D_FXLAST, D_STEP, D_WHO};
use dkrt_sdk::reply::UNKNOWN;

fn locked() -> crate::test_lock::TestGuard {
    crate::test_lock::LOCK.lock_with_package()
}

struct One([u32; DIAG_WORDS]);

impl DiagLink for One {
    fn is_present(&self) -> bool {
        true
    }
    fn read(&self, buf: &mut [u32; DIAG_WORDS]) -> usize {
        *buf = self.0;
        DIAG_WORDS
    }
}

fn reply(f: impl FnOnce(&mut [u32; DIAG_WORDS])) -> Reply {
    let mut w = [0u32; DIAG_WORDS];
    w[0] = dkrt_sdk::fault::DIAG_MAGIC;
    f(&mut w);
    Reply::read(&One(w)).unwrap()
}

/// The hang record with no package: the stop has no site when no call was pending, and no module is behind a site that was (the record is still written).
#[test]
fn the_hang_record_is_written_with_no_package() {
    let _g = locked();
    without_package(|| unsafe {
        let none = hang_site(0, 0, 0, 0);
        assert_eq!(
            (none.0, none.4),
            (SITE_NONE, None),
            "no call pending: no site"
        );
        let voice = hang_site(0, 0, (5 << 16) | 0x21, 0);
        assert_eq!(
            (voice.0, voice.2, voice.4),
            (SITE_VOICE, 5, None),
            "a voice call was pending: its site and type, no module"
        );
        let fx = hang_site(0, (3 << 16) | (2 << 8) | 0x11, 0, 0);
        assert_eq!(
            (fx.0, fx.1, fx.2, fx.4),
            (2, 0x11, 3, None),
            "an effect call was pending: its site, stage and offset, no module"
        );
    });
}

#[test]
fn the_picture_gathers_the_step_and_the_pending_call_from_both_records() {
    let mut b = Blame::new();
    let first = reply(|w| w[14] = 7);
    b.begin(&first);
    // the other record carries the module step and a pending effect call
    let other = reply(|w| {
        w[14] = 7;
        w[D_STEP] = 9;
        w[D_FXLAST] = (3 << 16) | (2 << 8) | STAGE_CALL;
    });
    assert!(b.record(&other), "a reply not seen yet");
    assert!(!b.record(&other), "the same reply twice is logged once");
    assert_eq!(b.step(), 9);
    assert_eq!(b.crumb(), 7);
    assert_eq!(b.first_reply(), *first.words());
    assert_eq!(b.m_fx, (3 << 16) | (2 << 8) | STAGE_CALL);
}

#[test]
fn a_new_stop_forgets_the_old_picture() {
    let mut b = Blame::new();
    b.begin(&reply(|w| w[D_STEP] = 4));
    assert_eq!(b.step(), 4);
    b.begin(&reply(|w| w[14] = 1));
    assert_eq!((b.step(), b.crumb()), (0, 1));
}

#[test]
fn who_runs_now_names_the_module_without_a_table() {
    let _g = locked();
    without_package(|| unsafe {
        let mut b = Blame::new();
        b.begin(&reply(|w| {
            for word in w.iter_mut().skip(2) {
                *word = UNKNOWN;
            }
            w[D_WHO] = 20;
        }));
        let (site, stage, id, last, _) = b.site();
        assert_eq!((site, stage, id, last), (3, STAGE_CALL, 96, 20));
        assert_eq!(b.step(), UNKNOWN, "the step was not asked for");
    });
}

#[test]
fn a_who_of_zero_with_no_table_names_nothing() {
    let _g = locked();
    without_package(|| unsafe {
        let mut b = Blame::new();
        b.begin(&reply(|w| {
            for word in w.iter_mut().skip(2) {
                *word = UNKNOWN;
            }
            w[D_WHO] = 0;
        }));
        assert_eq!(b.site().0, SITE_NONE);
    });
}
