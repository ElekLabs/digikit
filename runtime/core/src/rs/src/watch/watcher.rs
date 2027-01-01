//! The watch's driver: once per UI pass it reads the clock and the DSP's reply, hands what it read to the owners that decide, and carries out what they decide.
use super::blame::Blame;
use super::deadline::Deadline;
use super::diag_link::{DiagLink, FirmwareDiagLink};
use super::hang_recorder::{FirmwareHangRecorder, HangRecorder};
use super::health_snapshot::HealthSnapshot;
use super::liveness::{Liveness, Verdict};
use super::reply::{Reply, D_STEP};
use super::reply_log::{list_modules, log_words, ReplyLog};
use crate::dlog::{ev, INFO};
use crate::hooks;
use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};
use dkrt_abi::platform::Platform;
use dkrt_sdk::fault::{Hang, DIAG_WORDS, KIND_DSP};
use dkrt_sdk::*;

/// The DSP diagnostics are read once a second (blocks).
const DIAG_EVERY: u32 = 1500;
/// After the DSP was found stopped the watch reads on every pass for this many passes and logs each distinct reply it sees: the two reply
/// records (the DSP's two rings) alternate, and the breadcrumb of the step that stopped may be in only one of them.
const STOPPED_SAMPLES: u32 = 400;

/// 1 once the watch decided the DSP stopped. Read by `dkrt_diag`, the proofs and ABOUT.
#[no_mangle]
pub static mut DKRT_DSP_STOPPED: u32 = 0;

static mut WATCHER: Watcher = Watcher::new();

/// The watch of one run.
pub(crate) struct Watcher {
    next_diag: Deadline,
    /// `dl_diag` is in the image (decided at the first pass).
    probed: bool,
    present: bool,
    /// After the stop: passes left to sample.
    sampling: u32,
    /// The stop was declared where a hang may follow (see `HangRecorder::may_record`): decided at the stop, as the firmware's watch always did.
    hang_armed: bool,
    liveness: Liveness,
    log: ReplyLog,
    blame: Blame,
    snapshot: HealthSnapshot,
}

impl Watcher {
    pub(crate) const fn new() -> Self {
        Watcher {
            next_diag: Deadline::at(0),
            probed: false,
            present: false,
            sampling: 0,
            hang_armed: false,
            liveness: Liveness::new(),
            log: ReplyLog::new(),
            blame: Blame::new(),
            snapshot: HealthSnapshot::new(),
        }
    }

    /// One UI pass.
    pub(crate) unsafe fn tick<P: Platform, L: DiagLink, R: HangRecorder>(
        &mut self,
        p: &P,
        link: &L,
        rec: &R,
    ) {
        let Some(now) = p.blocks() else { return };
        if !self.probed {
            self.probed = true;
            self.present = link.is_present();
            self.next_diag = Deadline::after(now, DIAG_EVERY);
            self.liveness.begin(now);
            self.snapshot.begin(now);
            if !self.present {
                ev(logk::DSP_ABSENT, INFO, [0; 5]);
            }
            return;
        }
        if self.present {
            if self.sampling > 0 && self.liveness.is_stopped() {
                self.sampling -= 1;
                self.sample_stopped(p, link, rec, now);
            }
            if self.next_diag.is_due(now) {
                self.next_diag = Deadline::after(now, DIAG_EVERY);
                self.poll_diag(p, link, rec, now);
            }
        }
        self.snapshot.tick(now);
    }

    /// The heartbeat and whether the watch has seen one.
    fn heartbeat(&self) -> (bool, u32) {
        let last = self.liveness.last();
        (
            self.present && last.is_some(),
            last.map_or(0, |b| b.value()),
        )
    }

    /// A pass after the stop: log each reply not seen yet, as error events.
    unsafe fn sample_stopped<P: Platform, L: DiagLink, R: HangRecorder>(
        &mut self,
        p: &P,
        link: &L,
        rec: &R,
        now: u32,
    ) {
        let reply = Reply::read(link);
        // after the stop only the clock matters to the rule (the reply may be unusable or missing): a usable one can show the DSP running again
        let verdict = match &reply {
            Some(r) => self.judge(r, now),
            None => self.liveness.elapse(now),
        };
        // a reply that showed the DSP running again is no error to log
        if let Some(r) = &reply {
            if self.liveness.is_stopped() && r.has_header() && self.blame.record(r) {
                log_words(r.words(), r.len(), logk::F_ERROR);
            }
        }
        self.act(p, rec, verdict, &reply.unwrap_or(Reply::empty()));
    }

    unsafe fn poll_diag<P: Platform, L: DiagLink, R: HangRecorder>(
        &mut self,
        p: &P,
        link: &L,
        rec: &R,
        now: u32,
    ) {
        let Some(reply) = Reply::read(link) else {
            // no diagnostic block in the reply (a cleared record, or one the stopped DSP never finished): not a beat
            let verdict = self.liveness.observe(None, now);
            self.act(p, rec, verdict, &Reply::empty());
            return;
        };
        // the services read their guards' words: only from a table that is there
        if reply.len() >= DIAG_WORDS && reply.has_table() {
            hooks::watch_diag(reply.words());
        }
        // the words, raw: the first time, when a word other than a counter changed, and every ten seconds
        self.log.note(&reply, now);
        let verdict = self.judge(&reply, now);
        self.act(p, rec, verdict, &reply);
    }

    /// One reply to the rule. A reply with no beat in it (a wrong header, or too short to reach the heartbeat word) says nothing about the DSP: only the clock moves.
    fn judge(&mut self, reply: &Reply, now: u32) -> Verdict {
        match reply.beat() {
            Some(b) => self.liveness.observe(Some(b), now),
            None => self.liveness.elapse(now),
        }
    }

    /// What the rule decided about one reading, carried out. `reply` is what the stop and resume events name.
    unsafe fn act<P: Platform, R: HangRecorder>(
        &mut self,
        p: &P,
        rec: &R,
        verdict: Verdict,
        reply: &Reply,
    ) {
        // the one place the published flag is written: it follows the rule's state
        write_volatile(
            addr_of_mut!(DKRT_DSP_STOPPED),
            self.liveness.is_stopped() as u32,
        );
        // an if chain, not a `match`: see `tick.rs`
        if let Verdict::Stopped(last) = verdict {
            self.stop(last.map_or(0, |b| b.value()), rec, reply);
        } else if let Verdict::Resumed(b) = verdict {
            self.hang_armed = false;
            ev(
                logk::DSP_STOPPED,
                INFO,
                [
                    b.value(),
                    reply.voice_beat(),
                    reply.crumb(),
                    reply.dispatches(),
                    1,
                ],
            );
        } else if verdict == Verdict::Hang {
            // Not while the firmware takes or flashes an OS upgrade (a reset in the flash write would leave the container half written, finding 77 section 5): the
            // stop stays in the log. That is the one guard checked now; the others were decided at the stop.
            if self.hang_armed && hang_may_reset(p) {
                self.write_hang(rec);
            }
        }
    }

    /// The DSP stopped: say so (the stop event names the step: the heartbeat, the voice hook's beat, the last breadcrumb, the dispatch count), then every word of the
    /// reply follows as error events, and the passes to come sample the two records.
    unsafe fn stop<R: HangRecorder>(&mut self, hb: u32, rec: &R, reply: &Reply) {
        // a hang may follow only where the record may be written (that a beat was ever read is `Liveness`'s rule: it reports no hang before one)
        self.hang_armed = rec.may_record();
        ev(
            logk::DSP_STOPPED,
            logk::F_ERROR,
            [hb, reply.voice_beat(), reply.crumb(), reply.dispatches(), 0],
        );
        log_words(reply.words(), DIAG_WORDS, logk::F_ERROR);
        self.sampling = STOPPED_SAMPLES;
        list_modules();
        self.blame.begin(reply);
    }

    /// Write the hang record and reset (fault.rs). The site is the one with a call pending: an effect (the master or the send route) or a voice; with none, the stop was
    /// in the core itself and the record has no site.
    unsafe fn write_hang<R: HangRecorder>(&mut self, rec: &R) {
        let mut diag = self.blame.first_reply();
        diag[D_STEP] = self.blame.step();
        let step = self.blame.step();
        let (site, stage, id, last, module) = self.blame.site();
        ev(
            logk::FAULT_FOUND,
            logk::F_ERROR,
            [
                KIND_DSP | site << 8 | stage << 16,
                id,
                step,
                last,
                module.map_or(u32::MAX, |m| m as u32),
            ],
        );
        rec.record(&Hang {
            site,
            id,
            stage,
            step,
            last,
            module: module.unwrap_or(usize::MAX),
            diag,
        });
    }
}

/// May a stopped DSP end in the hang record and a soft reset? Not while the firmware takes or flashes an OS upgrade (finding 77, section 5).
pub(crate) fn hang_may_reset<P: Platform>(p: &P) -> bool {
    !p.os_upgrade_active()
}

pub(crate) fn dsp_stopped() -> bool {
    unsafe { read_volatile(addr_of!(DKRT_DSP_STOPPED)) != 0 }
}

/// The breadcrumb the DSP left when the watch decided it stopped (0: not stopped).
pub(crate) fn stop_crumb() -> u32 {
    unsafe {
        if dsp_stopped() {
            (*addr_of!(WATCHER)).blame.crumb()
        } else {
            0
        }
    }
}

pub(crate) fn heartbeat() -> (bool, u32) {
    unsafe { (*addr_of!(WATCHER)).heartbeat() }
}

/// Called once per UI-loop pass.
pub(crate) unsafe fn tick() {
    crate::dlog::run_tick();
    (*addr_of_mut!(WATCHER)).tick(
        &crate::platform::PLATFORM,
        &FirmwareDiagLink,
        &FirmwareHangRecorder,
    );
}

#[cfg(test)]
mod tests;
