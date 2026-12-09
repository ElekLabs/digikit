//! The idle gate's seat in the engine: what it reads of the guest after each chunk and how it is switched, woken and reported.

use super::idle_gate::{Change, Window};
use super::*;

/// The port values the two transport words are declared as (`ports/fw/project.toml`); the sequencer plays unless both read zero.
const TRANSPORT_WORDS: [&str; 2] = [
    "cf.project.value.transport_word.first",
    "cf.project.value.transport_word.second",
];

/// What the gate reads of the runtime's firmware: the transport words, resolved once per epoch, and the last ColdFire instruction counts.
#[derive(Default)]
pub(super) struct Probe {
    epoch: Option<u64>,
    words: Option<[u32; 2]>,
    /// The counts at the end of the previous chunk: (all instructions, idle-loop instructions).
    counts: Option<(u64, u64)>,
}

/// What `emu.idle` and `status` report.
pub struct IdleStatus {
    pub enabled: bool,
    /// The guest is left standing until a request, input or the end of a pause wakes it.
    pub asleep: bool,
    pub hold_s: f64,
    /// The firmware's transport words are known (a port of the image), so the gate can tell a playing sequencer from a stopped one.
    /// Without them it never sleeps.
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

    /// The two words that say the sequencer runs: the port values of the stock image the loaded firmware is made from. Unknown (so the gate
    /// never sleeps) without the repository's `ports/` or a port of this image.
    fn transport_words(&mut self) -> Option<[u32; 2]> {
        if self.idle_probe.epoch != Some(self.epoch) {
            self.idle_probe.epoch = Some(self.epoch);
            self.idle_probe.counts = None;
            self.idle_probe.words = self.read_transport_words();
        }
        self.idle_probe.words
    }

    fn read_transport_words(&self) -> Option<[u32; 2]> {
        let base_sha = &self.loaded.as_ref()?.base_sha;
        let root = runtime_patch::find_root(self.paths().repo_root.as_deref()).ok()?;
        let ports = patchkit::port::Registry::from_dir(&root.join("ports")).ok()?;
        let port = ports.find(base_sha)?;
        let word = |name: &str| u32::try_from(port.anchor(name)?.addr).ok();
        Some([word(TRANSPORT_WORDS[0])?, word(TRANSPORT_WORDS[1])?])
    }

    /// After a chunk of free running: feed the gate what the chunk showed.
    pub(super) fn observe_idle(&mut self, status: &elektron_native_boot::Status) {
        if !self.idle.enabled() || self.job.is_some() {
            return;
        }
        let Some(words) = self.transport_words() else {
            return;
        };
        let input_pending = !self.schedule.is_empty();
        let counts = (
            status.interpreted_instructions
                + status.idle_fast_forwarded_instructions
                + status.ram_clear_fast_forwarded_instructions,
            status.idle_fast_forwarded_instructions,
        );
        // The first chunk of an epoch has no earlier count: it adds nothing to the window.
        let (before_all, before_idle) = self.idle_probe.counts.replace(counts).unwrap_or(counts);
        let Some(runtime) = self.runtime.as_mut() else {
            return;
        };
        let (seconds, peak) = runtime.take_audio_activity();
        // A word that cannot be read counts as playing.
        let transport_active = words.iter().any(|&word| runtime.peek32(word) != Some(0));
        let change = self.idle.observe(Window {
            booted: status.main_ui_reached,
            seconds,
            peak,
            transport_active,
            input_pending,
            input_held: runtime.button_held(),
            cf_instructions: counts.0.saturating_sub(before_all),
            cf_idle_instructions: counts.1.saturating_sub(before_idle),
        });
        self.report_idle(change);
    }
}
