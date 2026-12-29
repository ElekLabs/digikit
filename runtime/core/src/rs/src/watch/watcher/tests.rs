use super::*;
use crate::fake_platform::FakePlatform;
use core::cell::{Cell, RefCell};
use dkrt_abi::profiles;
use dkrt_sdk::fault::DIAG_MAGIC;

fn locked() -> std::sync::MutexGuard<'static, ()> {
    let g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe { write_volatile(addr_of_mut!(DKRT_DSP_STOPPED), 0) };
    g
}

struct FakeLink {
    present: bool,
    reply: RefCell<Option<[u32; DIAG_WORDS]>>,
    /// How many words the DSP side wrote.
    len: Cell<usize>,
}

impl DiagLink for FakeLink {
    fn is_present(&self) -> bool {
        self.present
    }

    fn read(&self, buf: &mut [u32; DIAG_WORDS]) -> usize {
        match *self.reply.borrow() {
            Some(words) => {
                *buf = words;
                self.len.get()
            }
            None => 0,
        }
    }
}

struct FakeRecorder {
    allowed: Cell<bool>,
    recorded: RefCell<Vec<u32>>,
}

impl HangRecorder for FakeRecorder {
    fn may_record(&self) -> bool {
        self.allowed.get()
    }

    fn record(&self, hang: &Hang) {
        self.recorded.borrow_mut().push(hang.step);
    }
}

/// The watch over a fake clock, a scripted DSP and a recorder that counts.
struct Rig {
    p: FakePlatform,
    link: FakeLink,
    rec: FakeRecorder,
    watcher: Watcher,
    /// Which of the two reply records a frozen DSP sends next.
    flip: bool,
}

const PASS: u32 = 100;

impl Rig {
    fn new() -> Self {
        Rig {
            p: FakePlatform::new(profiles::DT2),
            link: FakeLink {
                present: true,
                reply: RefCell::new(None),
                len: Cell::new(DIAG_WORDS),
            },
            rec: FakeRecorder {
                allowed: Cell::new(true),
                recorded: RefCell::new(Vec::new()),
            },
            watcher: Watcher::new(),
            flip: false,
        }
    }

    fn reply(beat: u32, record: u32) -> [u32; DIAG_WORDS] {
        let mut w = [0u32; DIAG_WORDS];
        w[0] = DIAG_MAGIC;
        w[1] = beat;
        w[25] = 3;
        w[29] = record;
        w
    }

    /// UI passes for `blocks` blocks. A running DSP's beat is the block clock plus 100; a frozen one keeps its beat and sends its two records in turn, one block apart.
    fn pass(&mut self, blocks: u32, running: bool, frozen_at: u32) {
        let mut left = blocks;
        while left > 0 {
            self.p.tick(PASS);
            let now = self.p.clock.get().unwrap();
            let words = if running {
                Self::reply(now.wrapping_add(100), 1)
            } else {
                self.flip = !self.flip;
                Self::reply(frozen_at + self.flip as u32, 0x1000 + self.flip as u32)
            };
            *self.link.reply.borrow_mut() = Some(words);
            unsafe { self.watcher.tick(&self.p, &self.link, &self.rec) };
            left -= PASS;
        }
    }

    fn hangs(&self) -> usize {
        self.rec.recorded.borrow().len()
    }
}

/// A rig whose DSP has run for 6000 blocks (its beat 6100 at the last pass) and then froze: after this the watch has called it stopped.
fn stopped_rig() -> Rig {
    let mut r = Rig::new();
    r.pass(PASS, true, 0); // the probe
    r.pass(6000, true, 0);
    assert!(!dsp_stopped(), "a running DSP is not stopped");
    r.pass(4500, false, 6100);
    assert!(dsp_stopped(), "no beat for 4500 blocks: stopped");
    r
}

#[test]
fn a_dsp_that_runs_is_never_called_stopped() {
    let _g = locked();
    let mut r = Rig::new();
    r.pass(60000, true, 0);
    assert!(!dsp_stopped());
    assert_eq!(r.hangs(), 0);
    assert!(r.watcher.heartbeat().0);
}

#[test]
fn a_stop_that_lasts_ends_in_one_hang_record_with_the_module_step() {
    let _g = locked();
    let mut r = stopped_rig();
    assert_eq!(r.hangs(), 0, "not at the stop itself");
    r.pass(1400, false, 6100);
    assert_eq!(r.hangs(), 0, "inside the one second of grace");
    r.pass(300, false, 6100);
    assert_eq!(
        *r.rec.recorded.borrow(),
        vec![3],
        "at the deadline, with the step the replies carried"
    );
    r.pass(6000, false, 6100);
    assert_eq!(r.hangs(), 1, "reported once");
    assert!(dsp_stopped(), "the stop stays");
}

#[test]
fn a_dsp_that_runs_again_inside_the_grace_is_not_reset() {
    let _g = locked();
    let mut r = stopped_rig();
    r.pass(500, false, 6100);
    r.pass(PASS, true, 0);
    assert!(!dsp_stopped(), "running again, cleared at once");
    r.pass(10000, true, 0);
    assert_eq!(r.hangs(), 0);
    assert!(!dsp_stopped());
}

#[test]
fn no_hang_record_while_the_firmware_takes_an_os_upgrade_and_none_after_it() {
    let _g = locked();
    let mut r = stopped_rig();
    r.p.os_upgrade.set(true);
    r.pass(3000, false, 6100);
    assert_eq!(r.hangs(), 0, "withheld");
    assert!(dsp_stopped(), "the stop stays logged");
    r.p.os_upgrade.set(false);
    r.pass(3000, false, 6100);
    assert_eq!(
        r.hangs(),
        0,
        "the hang was reported once and withheld: no late reset"
    );
}

#[test]
fn no_hang_record_in_a_safe_boot() {
    let _g = locked();
    let mut r = Rig::new();
    r.rec.allowed.set(false);
    r.pass(PASS, true, 0);
    r.pass(6000, true, 0);
    r.pass(8000, false, 6100);
    assert!(dsp_stopped());
    assert_eq!(r.hangs(), 0);
}

#[test]
fn a_withheld_stop_that_ends_is_cleared() {
    let _g = locked();
    let mut r = stopped_rig();
    r.p.os_upgrade.set(true);
    r.pass(3000, false, 6100);
    r.pass(PASS, true, 0);
    assert!(!dsp_stopped());
}

#[test]
fn a_dsp_that_never_ran_and_sends_no_reply_is_not_called_stopped() {
    let _g = locked();
    let mut r = Rig::new();
    r.pass(PASS, true, 0);
    *r.link.reply.borrow_mut() = None;
    let mut left = 40000;
    while left > 0 {
        r.p.tick(PASS);
        unsafe { r.watcher.tick(&r.p, &r.link, &r.rec) };
        left -= PASS;
    }
    assert!(!dsp_stopped());
    assert_eq!(r.hangs(), 0);
}

#[test]
fn a_stopped_dsp_that_stops_answering_is_still_reset_once() {
    let _g = locked();
    let mut r = stopped_rig();
    *r.link.reply.borrow_mut() = None;
    let mut left = 6000;
    while left > 0 {
        r.p.tick(PASS);
        unsafe { r.watcher.tick(&r.p, &r.link, &r.rec) };
        left -= PASS;
    }
    assert_eq!(r.hangs(), 1);
}

#[test]
fn an_image_with_no_diagnostics_is_not_watched() {
    let _g = locked();
    let mut r = Rig::new();
    r.link.present = false;
    r.pass(PASS, false, 0);
    r.pass(60000, false, 0);
    assert!(!dsp_stopped());
    assert_eq!(r.watcher.heartbeat(), (false, 0));
}

#[test]
fn without_a_block_clock_the_watch_does_nothing() {
    let _g = locked();
    let mut r = Rig::new();
    r.p.clock.set(None);
    for _ in 0..1000 {
        unsafe { r.watcher.tick(&r.p, &r.link, &r.rec) };
    }
    assert!(!r.watcher.probed);
}

#[test]
fn a_reply_too_short_to_hold_the_heartbeat_says_nothing_about_it() {
    let _g = locked();
    let mut r = Rig::new();
    r.pass(PASS, true, 0);
    r.pass(6000, true, 0);
    r.link.len.set(1);
    r.pass(20000, false, 6100);
    assert!(!dsp_stopped(), "no beat is read from it: no stall counts");
    assert_eq!(r.hangs(), 0);
}

#[test]
fn a_stop_declared_where_no_hang_may_follow_stays_in_the_log_for_good() {
    let _g = locked();
    let mut r = Rig::new();
    r.rec.allowed.set(false); // before the first UI pass, or in a safe boot
    r.pass(PASS, true, 0);
    r.pass(6000, true, 0);
    r.pass(4500, false, 6100);
    assert!(dsp_stopped());
    r.rec.allowed.set(true); // the condition changes after the stop was declared
    r.pass(6000, false, 6100);
    assert!(dsp_stopped());
    assert_eq!(r.hangs(), 0, "the guards were decided at the stop");
}

#[test]
fn a_reply_that_shows_the_dsp_running_again_adds_nothing_to_the_blame() {
    let _g = locked();
    let mut r = stopped_rig();
    assert_eq!(r.watcher.blame.step(), 3);
    r.p.tick(PASS);
    let now = r.p.clock.get().unwrap();
    let mut words = Rig::reply(now.wrapping_add(100), 1);
    words[25] = 99;
    *r.link.reply.borrow_mut() = Some(words);
    unsafe { r.watcher.tick(&r.p, &r.link, &r.rec) };
    assert!(!dsp_stopped(), "the reply ended the stop");
    assert_eq!(
        r.watcher.blame.step(),
        3,
        "judged first: a healthy reply is not blamed (nor logged as an error)"
    );
}
