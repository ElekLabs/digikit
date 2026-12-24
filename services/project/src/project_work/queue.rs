//! The work the hooks asked for and the tick has not started yet. UI task only.
use super::events::{Event, Events};
use super::pending::HookRecords;
use super::save_fact::{self, SaveFact};
use super::scan::{ScanFor, SlotScan};
use super::slot_set::SlotSet;
use crate::current_project::CurrentProject;
use crate::dkp::Ignore;
use crate::env::Env;
use crate::open_project::{Change, Pair};
use dkrt_sdk::logk;

/// A piece of work to start, with the slot it is for.
#[derive(Clone, Copy)]
pub enum Work {
    /// The slot was cleared: its files go to the archive.
    Clear(u32),
    /// The slot was pasted over: its old files go to the archive and the source's file is copied to it.
    Paste(u32),
    /// A stock save ended: write the image under the fact's slot, name and stamp.
    Save(SaveFact),
    /// The slot became current: read its file.
    Load(u32),
    /// The setter got a value that is no slot (-1 or the live mirror): the project is left and none is current.
    Leave { setter_value: u32 },
    /// `dk_project_get` asked for the summary of the slot: read its file.
    Peek(u32),
    /// The first listing of the whole folder, for the data bit of `dk_project_list`.
    Index,
}

impl Work {
    /// The scan this work starts with, and its slot; `None` for work that needs no listing. (If-let chain, not a `match`: see `Task::prepare`.)
    pub fn scan(&self) -> Option<(ScanFor, u32)> {
        if let Work::Clear(slot) = *self {
            Some((ScanFor::Clear, slot))
        } else if let Work::Paste(slot) = *self {
            Some((ScanFor::Paste, slot))
        } else if let Work::Save(fact) = *self {
            Some((ScanFor::Save, fact.slot()))
        } else if let Work::Load(slot) = *self {
            Some((ScanFor::Load, slot))
        } else if let Work::Peek(slot) = *self {
            Some((ScanFor::Peek, slot))
        } else if let Work::Index = *self {
            Some((ScanFor::Index, 0))
        } else {
            None
        }
    }
}

/// What the hooks asked for and the tick has not started: the loads, saves, clears and pastes in the order they happened ([`Events`]), and the reads of the Project Manager. `ProjectService::tick` (UI task) fills it from the hooks and takes the next [`Work`] when the stage is idle.
pub struct WorkQueue {
    events: Events,
    /// The slot whose summary `dk_project_get` asked for: the latest request replaces an earlier one that was not started.
    peek: Option<u32>,
    /// The listing for the data bit: not started yet (zero: it starts when nothing else waits), started, or refused and waiting for its retry time.
    index: IndexAsk,
    index_retry_at: u32,
}

/// Where the listing for the data bit is.
#[repr(u8)] // zero first: the service is a bss static
#[derive(Clone, Copy, PartialEq, Eq)]
enum IndexAsk {
    NotStarted,
    Started,
    Refused,
}

/// A refused listing for the data bit is asked again after this time. It has its own clock: it never holds back the work of a project.
pub const INDEX_RETRY_MS: u32 = 5000;

impl WorkQueue {
    pub const fn new() -> WorkQueue {
        WorkQueue {
            events: Events::new(),
            peek: None,
            index: IndexAsk::NotStarted,
            index_retry_at: 0,
        }
    }

    /// Does nothing wait to start? A read for the Project Manager is no work a reload must wait for: it is not carried, and its `get`
    /// asks again.
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// Queue what the hooks recorded. `change` is what the setter's pair meant against the pair the image belongs to (`OpenProject`), with the pair it replaced. The record has no order
    /// between its kinds, so one pass queues them in the order that never loses or mixes data: the load and the save by their stamps, then the clears (lowest slot first), then the pastes.
    /// The save carries the stamp of the project it saved (the hook read it at the exit): when that is the stamp of the image before the load (and an image was open), the save is of the old project and goes
    /// first (it freezes the image the load is about to replace); otherwise it is of the loaded project (a New project saved into its slot) and goes after the load. A save before a clear
    /// archives the file it wrote; a save before a paste is the file the paste may copy or archive; a clear before a paste of the same slot leaves the copy. When a load came before this
    /// pass, the live mirror is the other project's: the fact keeps no record then (`SaveFact::taken`) and the save writes nothing.
    /// Stock's "save before loading" (YES) is one stock flow that saves and then loads: on the emulator a pass ran between the two, so the save's fact had its record (finding 168).
    pub fn add<E: Env + ?Sized>(
        &mut self,
        records: &HookRecords,
        change: Option<(Change, Option<Pair>)>,
        env: &mut E,
    ) {
        let load =
            change.and_then(|(change, before)| Self::load_of(change).map(|slot| (slot, before)));
        // a save whose stamp is neither the pair's before nor the one recorded since is of a project that was loaded and left between two passes: its image was never here
        let mut saved = records.saved;
        if let (Some((change, Some(before))), Some(fact)) = (change, saved) {
            let now = records.slot_set.map_or(before.stamp(), |pair| pair.stamp());
            if change != Change::Nothing
                && fact.stamp() != 0
                && fact.stamp() != before.stamp()
                && fact.stamp() != now
            {
                save_fact::refuse(env, fact.slot(), Ignore::SaveNoRecord, 0);
                saved = None;
            }
        }
        if let (Some((slot, before)), Some(fact)) = (load, saved) {
            // the stamp alone says it: a project in no slot that is saved and left in one pass is the old one too
            let of_old =
                before.is_some_and(|before| fact.stamp() != 0 && before.stamp() == fact.stamp());
            if of_old {
                self.push(Event::Save(fact.named_by_its_slot(env)), env);
                self.push(Event::Load(slot), env);
            } else {
                self.push(Event::Load(slot), env);
                self.push(Event::Save(fact), env);
            }
        } else if let Some((slot, _)) = load {
            self.push(Event::Load(slot), env);
        } else if let Some(fact) = saved {
            self.push(Event::Save(fact), env);
        }
        let cleared = SlotSet::of_bits(records.cleared);
        if !cleared.is_empty() {
            self.push(Event::Clear(cleared), env);
        }
        let pasted = SlotSet::of_bits(records.pasted);
        if !pasted.is_empty() {
            self.push(Event::Paste(pasted), env);
        }
    }

    /// The setter's value of the load that a change asks for (`u32::MAX` leaves the project).
    fn load_of(change: Change) -> Option<u32> {
        if let Change::Loaded(pair) | Change::Left(pair) = change {
            Some(pair.slot_value())
        } else {
            None
        }
    }

    /// An event that happened: last in the queue. A full queue drops its oldest event, and says so (the slot of the event that was lost).
    fn push<E: Env + ?Sized>(&mut self, event: Event, env: &mut E) {
        if let Some(lost) = self.events.push_back(event) {
            Self::lost(lost, env);
        }
    }

    fn lost<E: Env + ?Sized>(event: Event, env: &mut E) {
        if let Event::Save(fact) = event {
            save_fact::refuse(env, fact.slot(), Ignore::QueueFull, 0);
        } else {
            env.log(
                logk::PROJECT_IGNORED,
                [event.slot(), Ignore::QueueFull as u32, 0, 0, 0],
            );
        }
    }

    /// Put work back whose scan was refused: it is the next to start again, unless newer work of its kind came in meanwhile.
    pub fn requeue<E: Env + ?Sized>(&mut self, scan: &SlotScan, env: &mut E) {
        let (scan_for, slot) = (scan.scan_for(), scan.slot());
        if scan_for == ScanFor::Clear {
            self.push_front(Event::Clear(SlotSet::one(slot)), env);
        } else if scan_for == ScanFor::Paste {
            self.push_front(Event::Paste(SlotSet::one(slot)), env);
        } else if let (ScanFor::Save, Some(fact)) = (scan_for, scan.save_fact()) {
            self.push_front(Event::Save(fact), env);
        } else if scan_for == ScanFor::Peek {
            self.peek.get_or_insert(slot);
        } else if scan_for == ScanFor::Index {
            self.index = IndexAsk::NotStarted;
        } else {
            self.push_front(Event::Load(slot), env);
        }
    }

    fn push_front<E: Env + ?Sized>(&mut self, event: Event, env: &mut E) {
        if let Some(lost) = self.events.push_front(event) {
            Self::lost(lost, env);
        }
    }

    /// The store refused the listing for the data bit at `now`: it is asked again after `INDEX_RETRY_MS`.
    pub fn index_refused(&mut self, now: u32) {
        self.index = IndexAsk::Refused;
        self.index_retry_at = now.wrapping_add(INDEX_RETRY_MS);
    }

    /// Queue the read of the summary of `slot` (`dk_project_get`); a request that was not started is replaced.
    pub fn add_peek(&mut self, slot: u32) {
        self.peek = Some(slot);
    }

    /// Queue the quiet retry of a failed load of `slot`, unless a load is queued already.
    pub fn add_retry<E: Env + ?Sized>(&mut self, slot: u32, env: &mut E) {
        if !self.events.has_load() {
            self.push(Event::Load(slot), env);
        }
    }

    /// Drop what is not work any more, from the front: a save with no slot, a save into the slot whose
    /// load failed (it has no image to write and must not archive the slot's file: one IGNORED event and a toast, and the load goes again). Afterwards the front is a load, a save,
    /// a clear or a paste that `next` gives out, or the queue is empty. Safe to repeat.
    fn settle<E: Env + ?Sized>(&mut self, bound: &CurrentProject, env: &mut E) {
        while let Some(event) = self.events.front() {
            if let Event::Load(_) = event {
                return;
            }
            if let Event::Save(fact) = event {
                if fact.slot() > 127 {
                    self.events.pop_front();
                    continue;
                }
                if bound.failed_load() == Some(fact.slot()) {
                    self.events.pop_front();
                    save_fact::refuse(env, fact.slot(), Ignore::SaveSkipped, 0);
                    if !self.events.has_load() {
                        self.events.push_front(Event::Load(fact.slot()));
                    }
                    continue;
                }
            }
            return;
        }
    }

    /// Is the next work a save (which freezes the live image)?
    pub fn save_is_next<E: Env + ?Sized>(&mut self, bound: &CurrentProject, env: &mut E) -> bool {
        self.settle(bound, env);
        matches!(self.events.front(), Some(Event::Save(_)))
    }

    /// The next piece of work, or `None` when there is none yet: the events in the order they happened, then the reads of the Project Manager.
    pub fn next<E: Env + ?Sized>(&mut self, bound: &CurrentProject, env: &mut E) -> Option<Work> {
        self.settle(bound, env);
        if let Some(event) = self.events.front() {
            if let Event::Load(slot) = event {
                if env.live_op() != 0 {
                    return None;
                }
                self.events.pop_front();
                if slot > 127 {
                    return Some(Work::Leave { setter_value: slot });
                }
                return Some(Work::Load(slot));
            }
            if let Event::Clear(_) = event {
                return self.events.take_slot().map(Work::Clear);
            }
            if let Event::Paste(_) = event {
                return self.events.take_slot().map(Work::Paste);
            }
            self.events.pop_front();
            if let Event::Save(fact) = event {
                return Some(Work::Save(fact));
            }
        }
        // the Project Manager's reads wait for the work of the project; the listing for the data bit comes when nothing else is queued
        if let Some(slot) = self.peek {
            if env.live_op() != 0 {
                return None;
            }
            self.peek = None;
            return Some(Work::Peek(slot));
        }
        if self.index == IndexAsk::Refused
            && (env.now_ms().wrapping_sub(self.index_retry_at) as i32) >= 0
        {
            self.index = IndexAsk::NotStarted;
        }
        if self.index == IndexAsk::NotStarted {
            if env.live_op() != 0 {
                return None;
            }
            self.index = IndexAsk::Started;
            return Some(Work::Index);
        }
        None
    }
}
