//! The idle gate's seat in the engine: what it reads of the guest after each chunk and how it is switched, woken and reported.

use super::idle_gate::{Change, Window};
use super::*;

/// The transport words of the runtime's firmware, resolved once per epoch.
#[derive(Default)]
pub(super) struct Probe {
    epoch: Option<u64>,
    words: Option<[u32; 2]>,
}

/// What `emu.idle` and `status` report.
pub struct IdleStatus {
    pub enabled: bool,
    /// The guest is left standing until a request, input or the end of a pause wakes it.
    pub asleep: bool,
    pub hold_s: f64,
    /// The firmware's transport words are known, so the gate can tell a playing sequencer from a stopped one. Without them it never
    /// sleeps.
    pub supported: bool,
}

impl Engine {
    pub fn idle_status(&mut self) -> IdleStatus {
        IdleStatus {
            enabled: self.idle.enabled(),
            asleep: self.idle.asleep(),
            hold_s: self.idle.hold_s(),
            supported: self.transport_words().is_some(),
        }
    }

    /// `emu.idle {enabled, hold_s}`: switch the gate. The hold starts over.
    pub fn configure_idle(&mut self, enabled: bool, hold_s: Option<f64>) {
        let change = self.idle.configure(enabled, hold_s);
        self.report_idle(change);
    }

    /// Something asked for the guest: wake it and hold again. Nothing happens when it was awake, except the hold starting over.
    pub fn wake_idle(&mut self) {
        let change = self.idle.restart();
        self.report_idle(change);
    }

    fn report_idle(&mut self, change: Option<Change>) {
        let Some(change) = change else { return };
        if change == Change::Woke {
            // The wall clock moved on while the guest stood: pacing starts a new stretch, and the sink may have run dry.
            self.pacing.reset();
            self.woke = true;
        }
        self.emit(EngineEvent::Idle {
            idle: change == Change::Slept,
        });
    }

    /// Whether the guest woke since the last call (the sink ran dry meanwhile; that is not an underrun to report).
    pub fn take_woke(&mut self) -> bool {
        std::mem::take(&mut self.woke)
    }

    /// The two words that say the sequencer runs, from the device data of the loaded firmware.
    fn transport_words(&mut self) -> Option<[u32; 2]> {
        if self.idle_probe.epoch != Some(self.epoch) {
            self.idle_probe.epoch = Some(self.epoch);
            self.idle_probe.words = self.loaded.as_ref().and_then(|loaded| {
                let registry = plusdrive_format::device_profile::Registry::load().ok()?;
                registry.identify(&loaded.base_sha).ok()?.1.transport_words
            });
        }
        self.idle_probe.words
    }

    /// After a chunk of free running: feed the gate what the chunk showed.
    pub(super) fn observe_idle(&mut self, booted: bool) {
        if !self.idle.enabled() || self.job.is_some() {
            return;
        }
        let Some(words) = self.transport_words() else {
            return;
        };
        let input_pending = !self.schedule.is_empty();
        let Some(runtime) = self.runtime.as_mut() else {
            return;
        };
        let (seconds, peak) = runtime.take_audio_activity();
        // A word that cannot be read counts as playing.
        let transport_active = words.iter().any(|&word| runtime.peek32(word) != Some(0));
        let change = self.idle.observe(Window {
            booted,
            seconds,
            peak,
            transport_active,
            input_pending,
        });
        self.report_idle(change);
    }
}
