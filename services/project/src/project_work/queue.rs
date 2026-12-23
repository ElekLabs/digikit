//! The work the hooks asked for and the tick has not started yet. UI task only.
use super::events::{Event, Events};
use super::pending::HookRecords;
use super::save_fact::SaveFact;
use super::scan::{ScanFor, SlotScan};
use crate::current_project::CurrentProject;
use crate::dkp::Ignore;
use crate::env::Env;
use dkrt_sdk::logk;

/// One bit per slot 0 to 127 (byte `slot / 8`, bit `slot % 8`), the layout of the hooks' bitmaps.
#[derive(Clone, Copy)]
pub struct SlotSet([u8; 16]);

impl SlotSet {
    pub const fn new() -> SlotSet {
        SlotSet([0; 16])
    }
    fn is_empty(&self) -> bool {
        self.0 == [0; 16]
    }
    fn merge(&mut self, bits: &[u8; 16]) {
        let mut at = 0;
        while at < 16 {
            self.0[at] |= bits[at];
            at += 1;
        }
    }
    fn insert(&mut self, slot: u32) {
        self.0[(slot / 8) as usize] |= 1 << (slot % 8);
    }
    /// Remove and return the lowest slot of the set.
    fn take_first(&mut self) -> Option<u32> {
        let mut at = 0;
        while at < 16 {
            if self.0[at] != 0 {
                let mut bit = 0;
                while self.0[at] & (1 << bit) == 0 {
                    bit += 1;
                }
                self.0[at] &= !(1 << bit);
                return Some(at as u32 * 8 + bit);
            }
            at += 1;
        }
        None
    }
}

/// A piece of work to start, with the slot it is for.
#[derive(Clone, Copy)]
pub enum Work {
    /// The slot was cleared: its files go to the archive.
    Clear(u32),
    /// The slot was pasted over: its old files go to the archive and the source's file is copied to it.
    Paste(u32),
    /// A stock save ended: write the image under the fact's slot, name and stamp.
    Save(SaveFact),
    /// The current project was loaded from a file: copy the file under the live stamp the load gave (the bridge, `plan_bridge`).
    Bridge,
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

/// What the hooks asked for and the tick has not started: the loads and saves in the order they happened ([`Events`]), the slots cleared and pasted over, and the reads of the Project
/// Manager. `ProjectService::tick` (UI task) fills it from the hooks and takes the next [`Work`] when the stage is idle. The bridge of a load is no queued work: the current project
/// says when one is wanted (`CurrentProject::bridge_wanted`), so a load that is dropped or replaced neither loses nor repeats it.
pub struct WorkQueue {
    events: Events,
    cleared: SlotSet,
    pasted: SlotSet,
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
            cleared: SlotSet::new(),
            pasted: SlotSet::new(),
            peek: None,
            index: IndexAsk::NotStarted,
            index_retry_at: 0,
        }
    }

    /// Does nothing wait to start? A read for the Project Manager is no work a reload must wait for: it is not carried, and its `get`
    /// asks again.
    pub fn is_empty(&self) -> bool {
        self.events.is_empty() && self.cleared.is_empty() && self.pasted.is_empty()
    }

    /// Queue what the hooks recorded. A save goes before a load that came after it. Both in one record: the load is first only when it is of the saved slot (the setter's call and the
    /// save of the same project: a New project, or a save-as, `next` tells them apart), else the save was first, because a project that was loaded saves into its own slot.
    pub fn add(&mut self, records: &HookRecords) {
        let load_first = records
            .slot_set
            .zip(records.saved)
            .map(|(slot, fact)| fact.is_of(slot))
            .unwrap_or(false);
        if let (Some(slot), true) = (records.slot_set, load_first) {
            self.events.push_back(Event::Load(slot));
        }
        if let Some(fact) = records.saved {
            self.events.push_back(Event::Save(fact));
        }
        if let (Some(slot), false) = (records.slot_set, load_first) {
            self.events.push_back(Event::Load(slot));
        }
        self.cleared.merge(&records.cleared);
        self.pasted.merge(&records.pasted);
    }

    /// Put work back whose scan was refused: it is the next to start again, unless newer work of its kind came in meanwhile.
    pub fn requeue(&mut self, scan: &SlotScan) {
        let (scan_for, slot) = (scan.scan_for(), scan.slot());
        if scan_for == ScanFor::Clear {
            self.cleared.insert(slot);
        } else if scan_for == ScanFor::Paste {
            self.pasted.insert(slot);
        } else if scan_for == ScanFor::Save {
            self.events.push_front(Event::Save(scan.save_fact()));
        } else if scan_for == ScanFor::Peek {
            self.peek.get_or_insert(slot);
        } else if scan_for == ScanFor::Index {
            self.index = IndexAsk::NotStarted;
        } else {
            self.events.push_front(Event::Load(slot));
        }
    }

    /// Queue a load of `slot` (no hook asked for it).
    pub fn add_load(&mut self, slot: u32) {
        self.events.push_back(Event::Load(slot));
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
    pub fn add_retry(&mut self, slot: u32) {
        if !self.events.has_load() {
            self.events.push_back(Event::Load(slot));
        }
    }

    /// The next piece of work, or `None` when there is none yet: first the files of cleared and pasted slots, then the loads and saves in the order they happened, then the copy
    /// of a loaded file that is wanted.
    pub fn next<E: Env + ?Sized>(&mut self, bound: &CurrentProject, env: &mut E) -> Option<Work> {
        if let Some(slot) = self.cleared.take_first() {
            return Some(Work::Clear(slot));
        }
        if let Some(slot) = self.pasted.take_first() {
            return Some(Work::Paste(slot));
        }
        while let Some(event) = self.events.front() {
            if let Event::Load(slot) = event {
                // the stock setter writes only on a change: a call with the slot that is current is no load
                if slot as i32 == bound.slot().as_i32() {
                    self.events.pop_front();
                    continue;
                }
                // a load and the save of the same slot: a save-as keeps the data, a New project does not (`image_matches_live`)
                if let Some(Event::Save(fact)) = self.events.second() {
                    if fact.is_of(slot) && bound.is_bound() && bound.image_matches_live(&*env) {
                        self.events.pop_front();
                        continue;
                    }
                }
                if env.live_op() != 0 {
                    return None;
                }
                self.events.pop_front();
                if slot > 127 {
                    return Some(Work::Leave { setter_value: slot });
                }
                return Some(Work::Load(slot));
            }
            if let Event::Save(fact) = event {
                self.events.pop_front();
                if fact.slot() > 127 {
                    continue;
                }
                // a save into the slot whose load failed has no image to write and must not archive the slot's file: it is skipped (one IGNORED event) and the load goes again
                if bound.failed_load() == Some(fact.slot()) {
                    env.log(
                        logk::PROJECT_IGNORED,
                        [fact.slot(), Ignore::SaveSkipped as u32, 0, 0, 0],
                    );
                    if !self.events.has_load() {
                        self.events.push_front(Event::Load(fact.slot()));
                    }
                    continue;
                }
                return Some(Work::Save(fact));
            }
            self.events.pop_front();
        }
        // the copy under the live stamp of a load: right after the load, before the Project Manager's reads (it reads the store like a load)
        if bound.bridge_wanted() {
            if env.live_op() != 0 {
                return None;
            }
            return Some(Work::Bridge);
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
