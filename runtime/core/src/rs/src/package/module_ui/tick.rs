//! The UI pass of the module settings: one queued call or setting request per pass, each run unlocked on the UI task.

use super::call::{OUTCOME_BLOCKS, OUTCOME_PASSES};
use super::completion::Outcome;
use super::job::Job;
use super::kind::Kind;
use super::registry::{enrollment, locked};
use super::request::{GET, PUT};
use crate::package::module_scope::ModuleScope;
use crate::package::resident::{dlog, platform, settings, store};
use crate::package::{entry, module_cmds, records, settings_overlay};
use dkrt_abi::{mem::cstr_len, REC_CEIL};
use dkrt_sdk::proto::{E_MODULE_UI_CONFLICT, E_MODULE_UI_SCOPE, E_SET_NOKEY, E_SET_VALUE};
use dkrt_sdk::OK;

pub(super) unsafe fn read_setting(job: &Job) -> Outcome {
    let mut outcome = Outcome {
        revision: job.revision(),
        ..Outcome::EMPTY
    };
    let n = settings::module_get(
        job.rec() as u32 + 1,
        job.key(),
        outcome.value.as_mut_ptr(),
        job.max() as u32,
    );
    if n == E_SET_NOKEY {
        return outcome;
    }
    if n < 0 {
        outcome.result = n;
    } else if let Some(stored) = outcome
        .value
        .get(..n as usize)
        .filter(|stored| job.accepts(stored))
    {
        outcome.len = stored.len() as u8;
        outcome.present = true;
    } else {
        outcome.result = E_SET_VALUE;
    }
    outcome
}

/// Process at most one request per UI pass. A pending ticket remains visible during settings I/O. The pass serves the call and the
/// settings request in turn, so a stream of one kind cannot starve the other.
pub(crate) unsafe fn tick() {
    let (call_first, now) = locked(|registry| {
        registry.passes = registry.passes.wrapping_add(1);
        registry.call_first = !registry.call_first;
        let (now, limit) = match platform::fw_blocks() {
            Some(blocks) => (blocks, OUTCOME_BLOCKS),
            None => (registry.passes, OUTCOME_PASSES),
        };
        registry.age_out(now, limit);
        (registry.call_first, now)
    });
    serve(call_first, || tick_call(now), || tick_setting());
}

/// Run one of the two kinds of work: `first`'s kind when it has any, else the other's. Returns whether something ran.
pub(super) fn serve(
    call_first: bool,
    mut call: impl FnMut() -> bool,
    mut setting: impl FnMut() -> bool,
) -> bool {
    if call_first {
        call() || setting()
    } else {
        setting() || call()
    }
}

/// Run the queued query: the module's function runs unlocked on the UI task with the module as the source of what it logs. The unload
/// of a module also runs on the UI task (`reload::poll`, in the pass before this one), so the code stays until the call has returned.
pub(super) unsafe fn tick_call(now: u32) -> bool {
    let Some(job) =
        locked(|registry| registry.start_call(|rec| module_cmds::is_draining(rec), now))
    else {
        return false;
    };
    let rec = job.rec();
    let result = ModuleScope::run(rec, dlog::PHASE_CALLBACK, || {
        job.run(entry::ctx_ptr(rec) as *mut u8)
    });
    locked(|registry| registry.finish_call(&job, result, now));
    true
}

/// Run the next queued setting operation; false when there was none.
pub(super) unsafe fn tick_setting() -> bool {
    let job = locked(|registry| {
        let rec = (0..REC_CEIL)
            .map(|i| (registry.next_rec + i) % REC_CEIL)
            .find(|&rec| {
                enrollment(rec).is_some_and(|slot| slot.pending.ticket != 0)
                    && !module_cmds::is_draining(rec)
            })?;
        registry.next_rec = (rec + 1) % REC_CEIL;
        let slot = enrollment(rec)?;
        let request = slot.pending;
        let field = slot.descriptor.field(request.index)?;
        Some(Job::new(
            rec,
            request,
            field,
            slot.descriptor.bytes(),
            slot.revision(request.index),
        ))
    });
    let Some(job) = job else {
        return false;
    };
    let rec = job.rec();
    let outcome = apply(job);
    locked(|_| {
        if let Some(slot) = enrollment(rec) {
            slot.complete(outcome);
        }
    });
    true
}

/// Check the file by its exact store path. The module id comes from the enrolled record.
pub(super) unsafe fn check_file(rec: usize, leaf: &[u8]) -> Result<(), i32> {
    use dkrt_sdk::store::{path_ok, PATH_BYTES};
    let name = &records::module(rec).name;
    let id = &name[..cstr_len(name.as_ptr(), 31)];
    let mut path = [0; PATH_BYTES];
    let prefix = b"data/";
    let slash = prefix.len() + id.len();
    let end = slash + 1 + leaf.len();
    if end >= path.len() {
        return Err(E_SET_VALUE);
    }
    path[..prefix.len()].copy_from_slice(prefix);
    path[prefix.len()..slash].copy_from_slice(id);
    path[slash] = b'/';
    path[slash + 1..end].copy_from_slice(leaf);
    if path_ok(path.as_ptr(), path.len()) != Some(end) {
        return Err(E_SET_VALUE);
    }
    let file = store::find(path.as_ptr())?;
    if file.size == 0 {
        return Err(E_SET_VALUE);
    }
    Ok(())
}

pub(super) unsafe fn apply(mut job: Job) -> Outcome {
    let (rec, request) = (job.rec(), job.request());
    let mut before = read_setting(&job);
    if request.verb == GET {
        return before;
    }
    if settings_overlay::loaded() {
        before.result = E_MODULE_UI_SCOPE;
        return before;
    }
    if request.revision != job.revision() {
        before.result = E_MODULE_UI_CONFLICT;
        return before;
    }
    if before.result != OK && before.result != E_SET_VALUE {
        return before;
    }
    let client = rec as u32 + 1;
    let result = if request.verb == PUT {
        if job.kind() == Kind::FileName {
            if let Err(status) = check_file(rec, request.value()) {
                before.result = status;
                return before;
            }
        }
        if before.present && &before.value[..before.len as usize] == request.value() {
            return before;
        }
        entry::module_put(
            client,
            job.key(),
            request.value.as_ptr(),
            request.len as u32,
        )
    } else {
        if !before.present && before.result == OK {
            return before;
        }
        entry::module_remove(client, job.key())
    };
    if result != OK {
        before.result = result;
        return before;
    }
    job.refresh_revision();
    read_setting(&job)
}
