//! `PassClock`: tells a module that a track it owns began a pass (docs/plans/sequencer-change.md section 5).
//!
//! The firmware bumps a per-track pass counter at the wrap (`PassCounters`). `poll` runs in the UI pass before the service's owner is entered (`Ticker::pre_tick`), so the module's callback
//! may call the service's exports. For each owned track whose counter moved (and once when the track is first seen), it calls the owner's callback with the event `pass << 4 | track`
//! (`event`) as the module (`ModuleCallback::call`): at most once for a track in each pass of the UI. The callbacks and the counters last seen are a `Shared` of `TrigState`; the owners come from
//! `TrackOwners`. It also notices masks that came too late (`StepMasks::late_counts` rose for a track) and logs them (`ShapeLog`), naming the track and its owner. State is the private `Table`.
use crate::firmware::pass_counters::PassCounters;
use crate::shaping::pass_number::PassNumber;
use crate::shaping::shape_log::ShapeLog;
use crate::shaping::step_masks::StepMasks;
use crate::shaping::track_owners::{TrackOwners, TRACKS};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::module_callback::ModuleCallback;
use dkrt_abi::provider::Status;
use dkrt_abi::shared::Shared;
use dkrt_sdk::E_DECL_FULL;

/// Modules that can hold a pass callback at once.
pub const CALLBACKS: usize = 8;

#[derive(Clone, Copy)]
struct Row {
    /// The consumer (module record + 1); 0 is a free row.
    consumer: u8,
    call: Option<ModuleCallback>,
}

const FREE: Row = Row {
    consumer: 0,
    call: None,
};

struct Table {
    rows: [Row; CALLBACKS],
    last: [u32; TRACKS],
    /// Bit `t`: `last[t]` is the pass the callback was told.
    told: u16,
    /// The late-mask count of each track at the last look.
    late_seen: [u32; TRACKS],
}

impl Table {
    const fn new() -> Table {
        Table {
            rows: [FREE; CALLBACKS],
            last: [0; TRACKS],
            told: 0,
            late_seen: [0; TRACKS],
        }
    }

    fn register(&mut self, consumer: u8, call: ModuleCallback) -> Result<(), Status> {
        let at = self
            .rows
            .iter()
            .position(|r| r.consumer == consumer)
            .or_else(|| self.rows.iter().position(|r| r.consumer == 0))
            .ok_or(E_DECL_FULL)?;
        self.rows[at] = Row {
            consumer,
            call: Some(call),
        };
        Ok(())
    }

    fn forget(&mut self, consumer: u8) {
        for row in self.rows.iter_mut().filter(|r| r.consumer == consumer) {
            *row = FREE;
        }
    }

    /// The tracks whose late count (`now`) rose since the last look: `out[t]` is the count then.
    fn late_rose(&mut self, now: &[u32; TRACKS], out: &mut [Option<u32>; TRACKS]) {
        for (t, count) in now.iter().enumerate() {
            if *count != self.late_seen[t] {
                self.late_seen[t] = *count;
                out[t] = Some(*count);
            }
        }
    }

    /// The callbacks to run: for each track of `owners` with a callback whose counter (`pass_of`) moved since it was told, the callback and the event.
    fn due(
        &mut self,
        owners: &[u8; TRACKS],
        pass_of: impl Fn(u32) -> u32,
        out: &mut [Option<(ModuleCallback, u32)>; TRACKS],
    ) {
        for (t, owner) in owners.iter().enumerate() {
            let call = self
                .rows
                .iter()
                .find(|r| r.consumer == *owner && *owner != 0)
                .and_then(|r| r.call);
            let Some(call) = call else {
                self.told &= !(1 << t);
                continue;
            };
            let pass = pass_of(t as u32);
            if self.told >> t & 1 == 0 || self.last[t] != pass {
                self.told |= 1 << t;
                self.last[t] = pass;
                out[t] = Some((call, PassNumber::event(pass, t as u32)));
            }
        }
    }
}

pub(crate) struct PassClock(Shared<Table>);

impl PassClock {
    pub(crate) const fn new() -> PassClock {
        PassClock(Shared::new(Table::new()))
    }

    /// `consumer`'s callback for the tracks it owns, replacing its earlier one. `E_DECL_FULL` when too many modules hold one.
    pub(super) fn register<C: CoreApi>(
        &self,
        core: &C,
        consumer: u8,
        call: ModuleCallback,
    ) -> Result<(), Status> {
        self.0.with(core, |t| t.register(consumer, call))
    }

    /// `consumer` has no callback (its module unloads). Idempotent.
    pub(super) fn forget<C: CoreApi>(&self, core: &C, consumer: u8) {
        self.0.with(core, |t| t.forget(consumer));
    }

    /// `track` is not watched: its owner is told again the pass it owns it next.
    pub(super) fn restart<C: CoreApi>(&self, core: &C, track: u32) {
        self.0.with(core, |t| t.told &= !(1u16.wrapping_shl(track)));
    }

    /// Run the callbacks that are due. The UI pass calls this before the owner is entered; the callbacks run outside the masked section, on this task.
    pub(super) fn poll<C: CoreApi, P: PassCounters>(
        &self,
        core: &C,
        owners: &TrackOwners,
        masks: &StepMasks,
    ) {
        let owners = owners.owners(core);
        let mut due = [None; TRACKS];
        self.0.with(core, |t| t.due(&owners, P::pass, &mut due));
        let lates = masks.late_counts(core);
        let mut rose = [None; TRACKS];
        self.0.with(core, |t| t.late_rose(&lates, &mut rose));
        for (track, late) in rose.iter().enumerate() {
            if let (Some(late), owner @ 1..) = (late, owners[track]) {
                ShapeLog::mask_late(core, track as u32, owner, *late);
            }
        }
        for (call, event) in due.into_iter().flatten() {
            call.call(core, event);
        }
    }

    /// No callbacks, nothing told (the service starts or stops).
    pub(super) fn clear<C: CoreApi>(&self, core: &C) {
        self.0.with(core, |t| *t = Table::new());
    }
}

#[cfg(test)]
mod tests;
