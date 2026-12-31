//! The file operations of one piece of work: [`Task`] is one operation, [`TaskRun`] holds the list and the state of its run. UI task only (the tasks' jobs run in the I/O task).
use super::is_busy;
use super::writer::JobSpec;
use crate::current_project::{CurrentProject, WriteLive};
use crate::dkp::{self, Image, AREA, TOAST_SAVE_FAILED};
use crate::env::{Env, SlotRecord};
use crate::store_name::{self, Path};
use dkrt_sdk::logk;
use dkrt_sdk::proto::E_FULL;
use dkrt_sdk::{E_BUSY, E_NOT_FOUND, E_TOO_BIG, OK};

/// The most queued file operations of one piece of work.
pub const TASK_MAX: usize = 9;

/// Why a file goes to the archive.
#[derive(Clone, Copy)]
pub enum Moving {
    /// It does not belong to its slot any more.
    Out,
    /// It is at the path that is written next. It stays only when it holds one of these contents (`dkp::identity`): what the project loaded or wrote. No other file is
    /// written over.
    InTheWay([(u32, u32); 2]),
}

/// A queued file operation of one piece of work.
#[derive(Clone, Copy)]
#[repr(u8)] // zero first: the service is a bss static
pub enum Task {
    /// An unused entry of the list.
    Empty,
    /// Move the file at `from` to the archive: write its copy (named by its own header; by its file name when it cannot be read as a project), then remove `from`. `to` is the archive path, chosen at the first preparation and kept
    /// for every later one (a busy retry).
    Archive {
        from: Path,
        to: Option<Path>,
        why: Moving,
    },
    /// Write the live image as `to` for slot `slot` with the record `record` and write counter `counter`; then remove its superseded copies (one job: a failed removal leaves the
    /// project unsaved).
    WriteLive(WriteLive),
    /// Remove a superseded copy.
    Delete { path: Path },
    /// Copy the file at `from` to `to` for slot `slot` with the record `record` (counter 1).
    Copy {
        from: Path,
        to: Path,
        slot: u8,
        record: SlotRecord,
    },
}

/// What preparing a task gave.
#[allow(clippy::large_enum_variant)] // a value on the stack for one call
pub enum Prepared {
    /// The job to post.
    Job(JobSpec),
    /// There is nothing to do (a file that vanished, or that cannot be archived): the next task.
    Skip,
    /// The store answered busy with this status while the task was prepared: the same task again later.
    Busy(i32),
    /// A file that has to move or be copied cannot: the run ends with this status, so that nothing is written over it.
    Failed(i32),
}

/// Where a file goes in the archive.
enum ArchiveTarget {
    /// This path holds no file.
    Free(Path),
    /// A file of the same content (write counter and crc32) is archived already: the source only needs to go.
    Already,
    /// All `ARCHIVE_COPIES_MAX` paths hold other files.
    Full,
    /// The store was busy answering a probe with this status.
    Busy(i32),
}

/// Choose the archive path for a file: the first of `path_of(1..)` that holds no file. With `source`, the header identity of a file that can be read, a file at a path with that
/// content counts as the archive copy. A path is free only when the read says `E_NOT_FOUND`; a busy store is no answer (never "taken"); any other file or
/// status means the path is taken, so a path is skipped, never replaced. A candidate counts as the archive copy only when the whole file passes `dkp::check` and has the source's identity (write
/// counter and crc32): a header alone could match a truncated or corrupt copy, and the source would be removed. The probes read whole files into `buffer`, like every read of the device.
fn archive_target<E: Env + ?Sized>(
    env: &mut E,
    buffer: &mut Image,
    path_of: impl Fn(u32) -> Path,
    source: Option<(u32, u32)>,
) -> ArchiveTarget {
    let mut copy = 1;
    while copy <= store_name::ARCHIVE_COPIES_MAX {
        let path = path_of(copy);
        let size = env.read(path.as_bytes(), &mut buffer.0);
        if size == E_NOT_FOUND {
            return ArchiveTarget::Free(path);
        }
        if is_busy(size) {
            return ArchiveTarget::Busy(size);
        }
        if size >= 0
            && size as usize <= AREA
            && dkp::check(&buffer.0[..size as usize], env.device()).is_ok()
            && source == Some(dkp::identity(&buffer.0[..size as usize]))
        {
            return ArchiveTarget::Already;
        }
        copy += 1;
    }
    ArchiveTarget::Full
}

impl Task {
    /// Fill the job for this task: the bytes it writes go to `buffer`; a `WriteLive` freezes the bound project's image into it. (If-let chains, not a `match`: a match of this size
    /// compiles to a jump table, whose words the ColdFire ISA check of the packer reads as instructions.)
    pub fn prepare<E: Env + ?Sized>(
        &mut self,
        env: &mut E,
        bound: &mut CurrentProject,
        buffer: &mut Image,
    ) -> Prepared {
        let mut spec = JobSpec::new();
        if let Task::Archive { from, to, why } = self {
            let size = match read_source(env, from, buffer) {
                Ok(size) => size,
                Err(status) => return no_source(status),
            };
            if to.is_none() {
                // an archive file is never replaced: a name that was archived before takes the next free suffix
                let readable = dkp::check(&buffer.0[..size], env.device()).is_ok();
                let mut in_the_way = false;
                if let Moving::InTheWay(seen) = *why {
                    if readable && seen.contains(&dkp::identity(&buffer.0[..size])) {
                        return Prepared::Skip;
                    }
                    in_the_way = true;
                }
                let target = if readable {
                    let head = dkp::head_of(&buffer.0);
                    let source = dkp::identity(&buffer.0[..size]);
                    let path_of =
                        |copy| store_name::archive_path_copy(&head.name, head.stamp, copy);
                    archive_target(env, buffer, path_of, Some(source))
                } else {
                    let path_of = |copy| {
                        store_name::unread_path_copy(store_name::name_part(from.as_bytes()), copy)
                    };
                    archive_target(env, buffer, path_of, None)
                };
                match target {
                    ArchiveTarget::Free(path) => *to = Some(path),
                    ArchiveTarget::Already => {
                        spec.delete(*from);
                        return Prepared::Job(spec);
                    }
                    // with no free path the file stays; one that cannot be read, or that a write would replace, ends the run
                    ArchiveTarget::Full if readable && !in_the_way => return Prepared::Skip,
                    ArchiveTarget::Full => return Prepared::Failed(E_FULL),
                    ArchiveTarget::Busy(status) => return Prepared::Busy(status),
                }
                // the probes overwrote the buffer: the source again
                match read_source(env, from, buffer) {
                    Ok(again) if again == size => {}
                    // it changed between the two reads: the task again
                    Ok(_) => return Prepared::Busy(E_BUSY),
                    Err(status) => return no_source(status),
                }
            }
            let Some(path) = *to else {
                return Prepared::Skip;
            };
            spec.write(path, size as u32);
            spec.delete(*from);
            return Prepared::Job(spec);
        }
        if let Task::WriteLive(write) = *self {
            let used = bound.freeze_into(env, buffer, &write);
            spec.write(write.to, used);
            let mut at = 0;
            while at < write.superseded_count as usize {
                spec.delete(write.superseded[at]);
                at += 1;
            }
            return Prepared::Job(spec);
        }
        if let Task::Delete { path } = *self {
            spec.delete(path);
            return Prepared::Job(spec);
        }
        if let Task::Copy {
            from,
            to,
            slot,
            record,
        } = *self
        {
            let size = match read_source(env, &from, buffer) {
                Ok(size) => size,
                Err(status) => return no_source(status),
            };
            // a file that cannot be read is copied as it is
            let mut len = size as u32;
            if dkp::check(&buffer.0[..size], env.device()).is_ok() {
                let mut head = dkp::head_of(&buffer.0);
                head.slot = slot;
                head.name = record.name;
                head.name_len = store_name::trimmed_len_raw(&record.name) as u8;
                head.stamp = record.stamp;
                dkp::set_head(&mut buffer.0, &head);
                dkp::seal(&mut buffer.0, 1);
                len = head.used;
            }
            spec.write(to, len);
            return Prepared::Job(spec);
        }
        Prepared::Skip
    }
}

/// Read the file a task moves or copies into `buffer`: its size, or the status that says why there is none (`no_source`). A file above the buffer is `E_TOO_BIG`.
fn read_source<E: Env + ?Sized>(
    env: &mut E,
    from: &Path,
    buffer: &mut Image,
) -> Result<usize, i32> {
    let size = env.read(from.as_bytes(), &mut buffer.0);
    if size < 0 {
        Err(size)
    } else if size as usize > AREA {
        Err(E_TOO_BIG)
    } else {
        Ok(size as usize)
    }
}

/// What preparing a task gives when its source was not read: a busy store asks again, a file that is gone is nothing to do, one the store cannot hand out whole (too big,
/// damaged) fails the run.
fn no_source(status: i32) -> Prepared {
    if is_busy(status) {
        Prepared::Busy(status)
    } else if status == E_NOT_FOUND {
        Prepared::Skip
    } else {
        Prepared::Failed(status)
    }
}

/// What a save reports when its run ended: the SAVED event.
#[derive(Clone, Copy)]
pub struct SaveEnd {
    pub slot: u32,
    /// The bytes of the file.
    pub bytes: u32,
    /// Its write counter.
    pub counter: u32,
    /// The clock of the save's exit (its fact): `log_end` reports the time from it (`save_exit_to_file_ms`).
    pub since: u32,
}

/// Owns the tasks of one piece of work and where their run is: the planner fills it in place (`begin`, `push`), the tick prepares and posts the task at `at`. Reused for each piece
/// of work; its list holds stale entries beyond `count`.
pub struct TaskRun {
    tasks: [Task; TASK_MAX],
    count: usize,
    at: usize,
    /// A save: what to log when the run ended.
    save_end: Option<SaveEnd>,
    /// The status that ended the run: `OK`, or the last status of a write that gave up.
    result: i32,
    /// A run that is no save: the user is told when it ends refused (a clear, a paste).
    tells: bool,
    /// What the run leaves in the store for the data index: the slot, and 0 for none, 1 for no file, 2 for a file.
    data_slot: u32,
    data_state: u8,
}

impl TaskRun {
    pub const fn new() -> TaskRun {
        TaskRun {
            tasks: [Task::Empty; TASK_MAX],
            count: 0,
            at: 0,
            save_end: None,
            result: OK,
            tells: false,
            data_slot: 0,
            data_state: 0,
        }
    }

    /// Start a new list (in place): no tasks, no SAVED event, no change of the data index.
    pub fn begin(&mut self) {
        self.count = 0;
        self.at = 0;
        self.save_end = None;
        self.result = OK;
        self.tells = false;
        self.data_state = 0;
    }

    /// When the run ended well, `slot` has a file (`has`) or none.
    pub fn set_data_after(&mut self, slot: u32, has: bool) {
        self.data_slot = slot;
        self.data_state = if has { 2 } else { 1 };
    }

    /// What the run left for the data index, once it ended well.
    pub fn data_after(&self) -> Option<(u32, bool)> {
        if self.data_state == 0 || self.result != OK {
            None
        } else {
            Some((self.data_slot, self.data_state == 2))
        }
    }
    pub fn push(&mut self, task: Task) {
        if self.count < TASK_MAX {
            self.tasks[self.count] = task;
            self.count += 1;
        }
    }
    /// The run is a save: log SAVED with these facts when it ended.
    pub fn set_save_end(&mut self, end: SaveEnd) {
        self.save_end = Some(end);
    }

    /// The run is a clear or a paste: a refusal is told as a save's is.
    pub fn tell_refusal(&mut self) {
        self.tells = true;
    }

    pub fn finished(&self) -> bool {
        self.at >= self.count
    }
    pub fn current(&self) -> &Task {
        &self.tasks[self.at]
    }
    pub fn current_mut(&mut self) -> &mut Task {
        &mut self.tasks[self.at]
    }
    pub fn next_task(&mut self) {
        self.at += 1;
    }
    /// End the run with `status`: the tasks that are left do not run.
    pub fn abort(&mut self, status: i32) {
        self.result = status;
        self.at = self.count;
    }

    /// The job of the current task ended well: tell the bound project what that means for it. `true` when the live image was written.
    pub fn task_done(&self, bound: &mut CurrentProject) -> bool {
        // a save that archived the stale file of the current slot: that file is no longer the reason for `ignored`
        if let (Task::Archive { .. }, Some(end)) = (self.current(), self.save_end) {
            if bound.slot().index() == Some(end.slot) {
                bound.clear_ignored();
            }
        }
        if let Task::WriteLive(write) = *self.current() {
            bound.mark_written(&write);
            return true;
        }
        false
    }

    /// The run ended (all its tasks ran, or it was aborted): a save logs SAVED.
    pub fn log_end<E: Env + ?Sized>(&self, env: &mut E) {
        if let Some(end) = self.save_end {
            let ms = env.now_ms().wrapping_sub(end.since);
            env.log(
                logk::PROJECT_SAVED,
                [end.slot, end.bytes, end.counter, self.result as u32, ms],
            );
        }
        // the file was not written, moved or cleaned up: after a save the project stays unsaved, and a load after this may replace it
        if self.result != OK && (self.save_end.is_some() || self.tells) {
            env.toast(TOAST_SAVE_FAILED);
        }
    }

    /// The store was busy for `waited` ms with `status`: DEFERRED names the slot of a save (0 for other work).
    pub fn log_deferred<E: Env + ?Sized>(&self, env: &mut E, status: i32, waited: u32) {
        let slot = self.save_end.map(|end| end.slot).unwrap_or(0);
        env.log(
            logk::PROJECT_DEFERRED,
            [slot, status as u32, waited / 1000, 0, 0],
        );
    }
}

impl Default for TaskRun {
    fn default() -> Self {
        Self::new()
    }
}
