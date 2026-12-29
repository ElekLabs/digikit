//! The cached summary of one other project (`dk_project_get`): the slot that was asked for last, and what its file held.
use super::setting::{read_page, Page, ProjectSetting};
use super::summary::{ProjectModule, ProjectSummary};
use crate::bytes_equal::bytes_equal;
use crate::dkp::{self, Image, AREA};
use crate::env::{Env, ID_MAX};
use crate::project_work::{is_busy, plan, ScanResult};
use crate::store_name::{file_path, Path};
use dkrt_sdk::E_NOT_FOUND;

/// After a failed read of the wanted slot (a refused or busy store), the next `get` for it waits this long before it asks again. The retry has its own clock: it never holds back the
/// work of a project.
pub const PEEK_RETRY_MS: u32 = 5000;

/// Where the cached request is.
#[repr(u8)] // zero first: the service is a bss static
#[derive(Clone, Copy, PartialEq, Eq)]
enum PeekState {
    /// Nothing was asked for, or the answer was dropped.
    Idle,
    /// `slot` was asked for: the read is queued or runs.
    Wanted,
    /// `summary` holds the file of `slot`.
    Ready,
    /// `slot` has no usable file.
    Gone,
    /// The read of `slot` failed: it is not asked again before `retry_at`.
    Backoff,
}

/// What the cache says about a slot.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PeekAnswer {
    /// Not asked for (the cache holds another slot or nothing): the caller asks.
    Other,
    Wanted,
    Ready,
    Gone,
}

/// The most settings entries one read of another project's file keeps for `dk_project_settings` (the caller's `max` may be less).
pub const PAGE_MAX: usize = 4;

/// The most bytes one read of another project's file keeps for `dk_project_read`: a window of the file image (a file up to this size is kept whole, a larger one in windows that
/// start at the offset asked for). It is the service's one extra RAM for reading other projects' files.
pub const RAW_MAX: usize = 4096;

/// One summary: the last slot asked for. A request for another slot replaces it.
pub struct PeekCache {
    slot: u32,
    state: PeekState,
    retry_at: u32,
    summary: ProjectSummary,
    /// The file the summary was read from and its store hash then: a file that changed on the card behind the service (a card swap, an upload) has another hash and the
    /// summary is stale. The service's own writes `forget` the slot instead.
    file: Path,
    file_hash: u32,
    /// A settings page was asked for with the read: the module and the cursor, and what the read found.
    asked: bool,
    module_len: u8,
    module: [u8; ID_MAX],
    cursor: u32,
    found: bool,
    more: bool,
    count: u8,
    page: [ProjectSetting; PAGE_MAX],
    /// A page of the module list was asked for with the read: from entry `modules_start`; the read found `modules_count` modules and whether more follow.
    modules_asked: bool,
    modules_start: u32,
    modules_count: u8,
    modules_more: bool,
    modules: [ProjectModule; PAGE_MAX],
    /// Raw bytes were asked for with the read: the window starts at `raw_offset` and holds `raw_len` bytes of a file of `raw_total`.
    raw_asked: bool,
    raw_offset: u32,
    raw_len: u16,
    raw_total: u32,
    raw: [u8; RAW_MAX],
}

impl PeekCache {
    pub const fn new() -> PeekCache {
        PeekCache {
            slot: 0,
            state: PeekState::Idle,
            retry_at: 0,
            summary: ProjectSummary::new(),
            file: Path::EMPTY,
            file_hash: 0,
            asked: false,
            module_len: 0,
            module: [0; ID_MAX],
            cursor: 0,
            found: false,
            more: false,
            count: 0,
            page: [ProjectSetting::EMPTY; PAGE_MAX],
            modules_asked: false,
            modules_start: 0,
            modules_count: 0,
            modules_more: false,
            modules: [ProjectModule::EMPTY; PAGE_MAX],
            raw_asked: false,
            raw_offset: 0,
            raw_len: 0,
            raw_total: 0,
            raw: [0; RAW_MAX],
        }
    }

    /// What the cache holds for `slot`. A failed read answers `Wanted` until its retry time, then `Other`; a summary whose file has another store hash than at the read is `Other`
    /// (the caller asks again). (If-let chain, not a `match`: see `Task::prepare`.)
    pub fn answer<E: Env + ?Sized>(&self, slot: u32, env: &E) -> PeekAnswer {
        let now = env.now_ms();
        if self.state == PeekState::Idle || self.slot != slot {
            PeekAnswer::Other
        } else if self.state == PeekState::Backoff {
            if (now.wrapping_sub(self.retry_at) as i32) >= 0 {
                PeekAnswer::Other
            } else {
                PeekAnswer::Wanted
            }
        } else if self.state == PeekState::Ready {
            if env.store_hash(self.file.as_bytes()) != self.file_hash {
                PeekAnswer::Other
            } else {
                PeekAnswer::Ready
            }
        } else if self.state == PeekState::Gone {
            // "no file" holds while the file the slot's record names is still absent (or unusable, as it was) and the record names the same file
            let (file, hash) = Self::watch(env, slot);
            if bytes_equal(file.as_bytes(), self.file.as_bytes()) && hash == self.file_hash {
                PeekAnswer::Gone
            } else {
                PeekAnswer::Other
            }
        } else {
            PeekAnswer::Wanted
        }
    }

    /// What "no file" is checked against: the path the firmware's record of `slot` names now (none without a record) and the store hash there (0 for none).
    fn watch<E: Env + ?Sized>(env: &E, slot: u32) -> (Path, u32) {
        match env.slot_record(slot) {
            Some(record) => {
                let file = file_path(slot, &record.name);
                (file, env.store_hash(file.as_bytes()))
            }
            None => (Path::EMPTY, 0),
        }
    }

    /// `slot` has no usable file: remember what was looked at, to notice a file that appears.
    fn give_none<E: Env + ?Sized>(&mut self, env: &E) {
        let (file, hash) = Self::watch(env, self.slot);
        self.file = file;
        self.file_hash = hash;
        self.state = PeekState::Gone;
    }

    pub fn summary(&self) -> &ProjectSummary {
        &self.summary
    }

    /// `slot` is asked for: it replaces what the cache held. A read of the same slot again keeps what the earlier requests asked it to keep (the settings page and the raw
    /// window), so one read of the file serves a summary, a page and a raw range together.
    pub fn want(&mut self, slot: u32) {
        if self.slot != slot || self.state == PeekState::Idle {
            self.asked = false;
            self.modules_asked = false;
            self.raw_asked = false;
        }
        self.slot = slot;
        self.state = PeekState::Wanted;
    }

    /// `slot` is asked for with the raw bytes of its file from `offset`: the read keeps a window of up to `RAW_MAX` of them.
    pub fn want_raw(&mut self, slot: u32, offset: u32) {
        self.want(slot);
        self.raw_asked = true;
        self.raw_offset = offset;
    }

    /// Does the kept window cover this offset: it holds the byte there, or it ends the file and the offset is at or past the end?
    pub fn holds_raw(&self, offset: u32) -> bool {
        let end = self.raw_offset as usize + self.raw_len as usize;
        self.raw_asked
            && offset >= self.raw_offset
            && ((offset as usize) < end || end >= self.raw_total as usize)
    }

    /// The bytes of the kept window from `offset` (empty at or past the file's end) and the length of the whole file image. Call after `holds_raw(offset)`.
    pub fn raw(&self, offset: u32) -> (&[u8], u32) {
        let kept = &self.raw[..self.raw_len as usize];
        let from = (offset.saturating_sub(self.raw_offset) as usize).min(kept.len());
        (&kept[from..], self.raw_total)
    }

    /// `slot` is asked for with a page of the settings of `module` from `cursor`: the read of the file keeps that page too. `module` is at most `ID_MAX` bytes.
    pub fn want_settings(&mut self, slot: u32, module: &[u8], cursor: u32) {
        self.want(slot);
        self.asked = true;
        self.module_len = module.len() as u8;
        let mut i = 0;
        while i < module.len() {
            self.module[i] = module[i];
            i += 1;
        }
        self.cursor = cursor;
    }

    /// Does the kept page belong to this request?
    pub fn holds_page(&self, module: &[u8], cursor: u32) -> bool {
        self.asked
            && self.cursor == cursor
            && bytes_equal(&self.module[..self.module_len as usize], module)
    }

    /// The page the read kept: `None` when the file has no such module, else the entries and whether the module has more after them.
    pub fn page(&self) -> Option<(&[ProjectSetting], bool)> {
        if self.found {
            Some((&self.page[..self.count as usize], self.more))
        } else {
            None
        }
    }

    /// `slot` is asked for with a page of its module list from entry `start`: the read of the file keeps that page too.
    pub fn want_modules(&mut self, slot: u32, start: u32) {
        self.want(slot);
        self.modules_asked = true;
        self.modules_start = start;
    }

    /// Does the kept module page start at `start`?
    pub fn holds_modules(&self, start: u32) -> bool {
        self.modules_asked && self.modules_start == start
    }

    /// The module page the read kept and whether the list has more entries after it.
    pub fn modules(&self) -> (&[ProjectModule], bool) {
        (
            &self.modules[..self.modules_count as usize],
            self.modules_more,
        )
    }

    /// The files of `slot` changed: an answer for it is stale.
    pub fn forget(&mut self, slot: u32) {
        if self.slot == slot && (self.state == PeekState::Ready || self.state == PeekState::Gone) {
            self.state = PeekState::Idle;
        }
    }

    /// The read of the wanted slot failed at `now` (a refused or busy store): the next `get` asks again after `PEEK_RETRY_MS`.
    pub fn give_up(&mut self, now: u32) {
        if self.state == PeekState::Wanted {
            self.state = PeekState::Backoff;
            self.retry_at = now.wrapping_add(PEEK_RETRY_MS);
        }
    }

    /// The scan for the wanted slot ended: pick the file the loader would use, read it and keep its summary. A scan for another slot than the wanted one is stale (a newer request
    /// replaced it) and changes nothing. `Err`: the store refused the read of the file with this status (the caller treats it like a refused listing).
    pub fn finish<E: Env + ?Sized>(
        &mut self,
        env: &mut E,
        buffer: &mut Image,
        result: &ScanResult,
    ) -> Result<(), i32> {
        if self.state != PeekState::Wanted || self.slot != result.slot() {
            return Ok(());
        }
        let record = result.record();
        let Some(win) = plan::pick_winner(result.files(), &record) else {
            self.give_none(env);
            return Ok(());
        };
        let size = env.read(result.files()[win].path.as_bytes(), &mut buffer.0);
        if size == E_NOT_FOUND {
            self.give_none(env);
            return Ok(());
        }
        if size < 0 || is_busy(size) {
            return Err(size);
        }
        let Ok(head) = dkp::check(&buffer.0[..(size as usize).min(AREA)], env.device()) else {
            self.give_none(env);
            return Ok(());
        };
        self.file = result.files()[win].path;
        self.file_hash = env.store_hash(self.file.as_bytes());
        self.summary.read_image(&buffer.0, self.slot, head.counter);
        self.found = false;
        self.count = 0;
        if self.asked {
            let module = &self.module[..self.module_len as usize];
            if let Page::Entries { count, more } =
                read_page(&buffer.0, module, self.cursor, &mut self.page)
            {
                self.found = true;
                self.count = count as u8;
                self.more = more;
            }
        }
        self.modules_count = 0;
        self.modules_more = false;
        if self.modules_asked {
            let (count, more) = ProjectSummary::read_modules(
                &buffer.0,
                self.modules_start as usize,
                &mut self.modules,
            );
            self.modules_count = count as u8;
            self.modules_more = more;
        }
        if self.raw_asked {
            let total = head.used as usize;
            let from = (self.raw_offset as usize).min(total);
            let n = (total - from).min(RAW_MAX);
            self.raw[..n].copy_from_slice(&buffer.0[from..from + n]);
            self.raw_len = n as u16;
            self.raw_total = total as u32;
        }
        self.state = PeekState::Ready;
        Ok(())
    }
}

impl Default for PeekCache {
    fn default() -> Self {
        Self::new()
    }
}
