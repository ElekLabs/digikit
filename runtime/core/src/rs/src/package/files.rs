//! UI-task read-only listing service. Queue state is serialized only for short
//! copies. The listing state of a request is a block from the arena (a `Listing`
//! header, then the provider's state of `Storage::list_state_bytes`), taken when
//! the listing starts and freed when it ends, is cancelled or its module retires;
//! at most `MAX_LISTINGS` exist at once across all modules. No lock/model borrow
//! spans firmware calls or module callbacks. DT2 calls can block; one operation is
//! not a latency bound. The storage routes are in storage_adapter.rs.
//!
//! A consumer that does not poll (and is not notified) for `EXPIRE_BLOCKS` firmware blocks (10 s of emulated time at 1500 blocks a second) has abandoned
//! its listing: the next tick frees the block and cancels the request, and the client's next `poll` of that ticket gives `E_LOST` (the closest existing
//! code; there is no timeout code). A request of the same client replaces the expired state. Without a block counter nothing expires.
use crate::package::module_scope::ModuleScope;
use core::ptr::{addr_of, addr_of_mut, null_mut};
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_abi::storage::{DirEntry, EntryKind, ListStep};
use dkrt_sdk::{
    api::FilesEventFn,
    files::*,
    files_job::{Broker, EventState, Handle, Outcome, Poll, Ticket},
    *,
};

#[derive(Clone, Copy)]
struct Request {
    root: u32,
    path: [u8; PATH_BYTES],
    notify: Option<FilesEventFn>,
    context: *mut u8,
}
#[derive(Clone, Copy)]
struct ClientInfo {
    handle: u32,
    ticket: u32,
    notify: Option<FilesEventFn>,
    context: *mut u8,
    /// The listing of `ticket` was abandoned and freed: `poll` of it gives `E_LOST` until a new request or a cancel.
    expired: bool,
}
const INFO: ClientInfo = ClientInfo {
    handle: 0,
    ticket: 0,
    notify: None,
    context: core::ptr::null_mut(),
    expired: false,
};
/// The owners of a listing client: one per loader record (`REC_MAX`), a content module's or a service file's. The owner index is the record index, the number
/// `dlog::current_source` names less one.
const OWNERS: usize = dkrt_abi::REC_MAX;
static mut JOBS: Broker<OWNERS, Request, FileEntry> = Broker::new();
static mut INFO_ROWS: [ClientInfo; OWNERS] = [INFO; OWNERS];
// 0 retired/uninitialized, 1 initializing, 2 ready. Only init scope can attach.
static mut READY: [u8; OWNERS] = [0; OWNERS];
static mut INIT_SCOPE: usize = usize::MAX;
static mut TICKING: bool = false;
static mut SCHED_ERROR: i32 = 0;

unsafe fn locked<T>(f: impl FnOnce(&mut Broker<OWNERS, Request, FileEntry>) -> T) -> T {
    let sr = crate::package::resident::platform::irq_mask();
    let result = f(&mut *addr_of_mut!(JOBS));
    crate::package::resident::platform::irq_restore(sr);
    result
}
pub unsafe fn init_begin(owner: usize) {
    locked(|_| {
        READY[owner] = 1;
        INIT_SCOPE = owner;
        INFO_ROWS[owner] = INFO;
    });
}
pub unsafe fn ready(owner: usize) {
    locked(|_| {
        READY[owner] = 2;
        if INIT_SCOPE == owner {
            INIT_SCOPE = usize::MAX;
        }
    });
}
/// Loader calls before every rollback/free and teardown, including failed init.
/// False means keep module code/context allocated until its leases return.
pub unsafe fn retire(owner: usize) -> bool {
    locked(|jobs| {
        READY[owner] = 0;
        INFO_ROWS[owner] = INFO;
        if INIT_SCOPE == owner {
            INIT_SCOPE = usize::MAX;
        }
        let quiet = jobs.retire(owner).unwrap_or(false);
        // A step of this owner may be running (`busy`): its listing is freed when that step ends, else now.
        let mut i = 0;
        while i < MAX_LISTINGS {
            let l = LISTINGS[i];
            if !l.is_null() && (*l).owner == owner as u32 {
                kill(i);
            }
            i += 1;
        }
        quiet
    })
}
/// Is record `owner` (a module or a service file) inside its `init` now? The check that `client` and the settings client share.
pub unsafe fn in_init(owner: usize) -> bool {
    owner < OWNERS && INIT_SCOPE == owner && READY[owner] == 1
}
/// Test only: 0 retired, 1 in `init`, 2 ready.
#[cfg(test)]
pub unsafe fn ready_state(owner: usize) -> u8 {
    READY[owner]
}
pub unsafe fn client() -> i32 {
    locked(|jobs| {
        let source = crate::package::resident::dlog::current_source();
        if source == 0 {
            return E_NOT_FOUND;
        }
        let owner = source as usize - 1;
        if owner >= OWNERS || INIT_SCOPE != owner || READY[owner] != 1 {
            return E_NOT_FOUND;
        }
        match jobs.attach(owner) {
            Ok(handle) => {
                INFO_ROWS[owner].handle = handle.id();
                handle.id() as i32
            }
            Err(error) => error,
        }
    })
}
/// Is a path of `n` bytes too long for `root`? The store's limit is the store path (159 bytes); the samples root's is the device's own
/// (`DeviceProfile::sample_path_max`, from the device file). The empty path is the root itself.
pub(crate) fn path_too_big<P: dkrt_abi::package_platform::PackagePlatform>(
    p: &P,
    root: u32,
    n: usize,
) -> bool {
    (root == STORE && n > 159) || (root == SAMPLES && n != 0 && n > p.sample_path_max() as usize)
}

pub unsafe fn list(
    client: u32,
    root: u32,
    path: *const u8,
    notify: Option<FilesEventFn>,
    context: *mut u8,
) -> i32 {
    list_with(
        &crate::package::resident::platform::PLATFORM,
        client,
        root,
        path,
        notify,
        context,
    )
}

/// Most listings at once, across all modules.
const MAX_LISTINGS: usize = 2;
/// Firmware blocks without a poll or notification after which a listing is abandoned (10 s at 1500 blocks a second).
const EXPIRE_BLOCKS: u32 = 15000;

/// The state of one listing, in front of the provider's state in one arena block. The header is 16 bytes, so the provider state that follows is
/// 16-byte aligned. `busy` is set while a tick step uses the block (under `locked`); a block is freed only when it is not busy, else the step frees it.
/// `seen` is the block count at the start or at the last poll or notification of the consumer (0 without a counter).
#[repr(C, align(16))]
struct Listing {
    owner: u32,
    ticket: u32,
    seen: u32,
    opened: bool,
    dead: bool,
    busy: bool,
}
static mut LISTINGS: [*mut Listing; MAX_LISTINGS] = [null_mut(); MAX_LISTINGS];

#[cfg(not(test))]
unsafe fn take(bytes: usize) -> *mut u8 {
    let a = crate::package::resident::arena::alloc(bytes as u32);
    if a.is_null() {
        null_mut()
    } else {
        a.ptr()
    }
}
#[cfg(not(test))]
unsafe fn give(p: *mut u8) {
    crate::package::resident::arena::free(dkrt_abi::dev_addr::DevAddr::of_ptr(p));
}
// The arena runs on 32-bit addresses; host tests take the blocks from the host heap and count them.
#[cfg(test)]
static mut TEST_LIVE: usize = 0;
#[cfg(test)]
static mut TEST_NOMEM: bool = false;
/// Most blocks the test arena holds at once.
#[cfg(test)]
static mut TEST_CAP: usize = usize::MAX;
#[cfg(test)]
unsafe fn take(bytes: usize) -> *mut u8 {
    if TEST_NOMEM || TEST_LIVE >= TEST_CAP {
        return null_mut();
    }
    let base =
        std::alloc::alloc_zeroed(std::alloc::Layout::from_size_align(bytes + 16, 16).unwrap());
    *(base as *mut usize) = bytes + 16;
    TEST_LIVE += 1;
    base.add(16)
}
#[cfg(test)]
unsafe fn give(p: *mut u8) {
    let base = p.sub(16);
    std::alloc::dealloc(
        base,
        std::alloc::Layout::from_size_align(*(base as *mut usize), 16).unwrap(),
    );
    TEST_LIVE -= 1;
}

/// Free the block of slot `i`. The caller holds `locked` and knows no step uses it.
unsafe fn release(i: usize) {
    let l = LISTINGS[i];
    LISTINGS[i] = null_mut();
    if !l.is_null() {
        give(l as *mut u8);
    }
}
/// The listing of slot `i` is no longer wanted: free it now, or, when a tick step uses it, mark it so that the step frees it. Under `locked`.
unsafe fn kill(i: usize) {
    (*LISTINGS[i]).dead = true;
    if !(*LISTINGS[i]).busy {
        release(i);
    }
}

pub unsafe fn list_with<P: PackagePlatform>(
    p: &P,
    client: u32,
    root: u32,
    path: *const u8,
    notify: Option<FilesEventFn>,
    context: *mut u8,
) -> i32 {
    if path.is_null() {
        return E_SEL_PATH;
    }
    if root != SAMPLES && root != STORE {
        return E_FORMAT;
    }
    let mut request = Request {
        root,
        path: [0; PATH_BYTES],
        notify,
        context,
    };
    let mut i = 0;
    while i < PATH_BYTES {
        request.path[i] = *path.add(i);
        if request.path[i] == 0 {
            break;
        }
        i += 1;
    }
    let n = match path_len(&request.path) {
        Some(n) => n,
        None => return E_SEL_PATH,
    };
    if path_too_big(p, root, n) {
        return E_TOO_BIG;
    }
    locked(|jobs| {
        if SCHED_ERROR != 0 {
            return SCHED_ERROR;
        }
        let owner = match INFO_ROWS
            .iter()
            .position(|row| row.handle == client && client != 0)
        {
            Some(owner) => owner,
            None => return E_NOT_FOUND,
        };
        // A new request replaces the one of this client: its old listing is released first (when a step uses it, it is marked and the step frees it).
        // Then a slot and memory must be free, else E_BUSY or E_NOMEM (the old request then ends with an error).
        let old = LISTINGS
            .iter()
            .position(|&l| !l.is_null() && (*l).owner == owner as u32 && !(*l).dead);
        if let Some(i) = old {
            kill(i);
        }
        let slot = match LISTINGS.iter().position(|l| l.is_null()) {
            Some(i) => i,
            None => return E_BUSY,
        };
        let block = take(core::mem::size_of::<Listing>() + p.list_state_bytes(root));
        if block.is_null() {
            return E_NOMEM;
        }
        match jobs.begin(Handle::from_id(client), request) {
            Ok(ticket) => {
                let l = block as *mut Listing;
                l.write(Listing {
                    owner: owner as u32,
                    ticket: ticket.id(),
                    seen: p.blocks().unwrap_or(0),
                    opened: false,
                    dead: false,
                    busy: false,
                });
                LISTINGS[slot] = l;
                INFO_ROWS[owner] = ClientInfo {
                    handle: client,
                    ticket: ticket.id(),
                    notify: request.notify,
                    context: request.context,
                    expired: false,
                };
                ticket.id() as i32
            }
            Err(error) => {
                give(block);
                error
            }
        }
    })
}
pub unsafe fn poll(client: u32, ticket: u32, out: *mut u8, capacity: u32) -> i32 {
    poll_with(
        &crate::package::resident::platform::PLATFORM,
        client,
        ticket,
        out,
        capacity,
    )
}
pub(crate) unsafe fn poll_with<P: PackagePlatform>(
    p: &P,
    client: u32,
    ticket: u32,
    out: *mut u8,
    capacity: u32,
) -> i32 {
    // Validate before consuming even if no row is currently available.
    if out.is_null()
        || capacity < core::mem::size_of::<FileEntry>() as u32
        || (out as usize).checked_add(304).is_none()
    {
        return E_FORMAT;
    }
    let result = locked(|jobs| {
        // An abandoned listing (freed by `tick`) answers its ticket with `E_LOST`.
        if INFO_ROWS.iter().any(|row| {
            row.expired
                && row.handle == client
                && client != 0
                && row.ticket == ticket
                && ticket != 0
        }) {
            return Err(E_LOST);
        }
        if SCHED_ERROR != 0 {
            return Err(
                if INFO_ROWS.iter().any(|row| {
                    row.handle == client && client != 0 && row.ticket == ticket && ticket != 0
                }) {
                    SCHED_ERROR
                } else {
                    E_NOT_FOUND
                },
            );
        }
        let polled = jobs.poll(Handle::from_id(client), Ticket::from_id(ticket));
        if polled.is_ok() {
            touch(ticket, p.blocks());
        }
        polled
    });
    match result {
        Ok(Poll::Pending) => 0,
        Ok(Poll::Row(row)) => {
            core::ptr::copy_nonoverlapping(addr_of!(row) as *const u8, out, 304);
            1
        }
        Ok(Poll::Done) => 2,
        Ok(Poll::Error(error)) | Err(error) => error,
    }
}
/// The consumer of the listing of `ticket` polled or was notified at block count `now`. Under `locked`.
unsafe fn touch(ticket: u32, now: Option<u32>) {
    let mut i = 0;
    while i < MAX_LISTINGS {
        let l = LISTINGS[i];
        if !l.is_null() && (*l).ticket == ticket && !(*l).dead {
            (*l).seen = now.unwrap_or(0);
        }
        i += 1;
    }
}
pub unsafe fn cancel(client: u32, ticket: u32) -> i32 {
    locked(|jobs| {
        // The request of an abandoned listing is already cancelled: this clears the expired state.
        if let Some(row) = INFO_ROWS.iter_mut().find(|row| {
            row.expired
                && row.handle == client
                && client != 0
                && row.ticket == ticket
                && ticket != 0
        }) {
            *row = ClientInfo {
                handle: client,
                ..INFO
            };
            return OK;
        }
        match jobs.cancel(Handle::from_id(client), Ticket::from_id(ticket)) {
            Ok(()) => {
                let mut i = 0;
                while i < MAX_LISTINGS {
                    let l = LISTINGS[i];
                    if !l.is_null() && (*l).ticket == ticket && !(*l).dead {
                        kill(i);
                    }
                    i += 1;
                }
                for row in &mut INFO_ROWS {
                    if row.handle == client && row.ticket == ticket {
                        row.ticket = 0;
                        row.notify = None;
                        row.context = core::ptr::null_mut();
                    }
                }
                OK
            }
            Err(error) => error,
        }
    })
}

/// One step of the listing `l` of request `request`: open it on the first step, then one `list_next`. `Pending` (also the store lock taken, `E_BUSY`)
/// is asked again on a later step. An entry becomes the row: the request path, `/` and the entry's name. Only a tick step calls this, with `l` busy.
unsafe fn step<P: PackagePlatform>(
    p: &P,
    l: *mut Listing,
    request: &Request,
) -> Result<Outcome<FileEntry>, i32> {
    let parent = path_len(&request.path).ok_or(E_SEL_PATH)?;
    let state = (l as *mut u8).add(core::mem::size_of::<Listing>());
    if !(*l).opened {
        p.list_open(request.root, &request.path[..parent], state)?;
        (*l).opened = true;
    }
    let mut e = DirEntry::empty();
    match p.list_next(state, &mut e) {
        Ok(ListStep::End) => return Ok(Outcome::Done),
        Ok(ListStep::Pending) => return Ok(Outcome::Pending),
        Err(error) if error == E_BUSY => return Ok(Outcome::Pending),
        Err(error) => return Err(error),
        Ok(ListStep::Entry) => {}
    }
    let name = e.name();
    let at = parent + if parent != 0 { 1 } else { 0 };
    if at + name.len() >= PATH_BYTES {
        return Err(E_TOO_BIG);
    }
    let mut row = FileEntry::empty();
    row.path[..parent].copy_from_slice(&request.path[..parent]);
    if parent != 0 {
        row.path[parent] = b'/';
    }
    row.path[at..at + name.len()].copy_from_slice(name);
    if path_len(&row.path) != Some(at + name.len()) || name.is_empty() || name.contains(&b'/') {
        return Err(E_BAD_STORE);
    }
    if e.stat.kind == EntryKind::Dir {
        row.kind = DIRECTORY;
    } else {
        row.kind = FILE;
        if e.stat.hash_valid {
            row.flags = SIZE_VALID | HASH_VALID;
            row.size_bytes = e.stat.size;
            row.hash_kind = e.stat.hash_kind as u32;
            row.hash = e.stat.hash;
        } else if e.stat.size != 0 {
            row.flags = SIZE_VALID;
            row.size_bytes = e.stat.size;
        }
    }
    Ok(Outcome::Row(row))
}

// Steps per pass: at most MAX_STEPS provider steps, within BUDGET_BLOCKS firmware blocks (the counter runs at 1500/s, so about 5 ms).
const MAX_STEPS: u32 = 32;
const BUDGET_BLOCKS: u32 = 8;
// Step cap when the firmware's counter is not there.
const FALLBACK_STEPS: u32 = 8;

/// Several provider steps, each with its deferred callback, per UI pass within a time budget, independent of slot0.
pub unsafe fn tick() {
    tick_with(&crate::package::resident::platform::PLATFORM)
}

pub(crate) unsafe fn tick_with<P: PackagePlatform>(p: &P) {
    let entered = locked(|_| {
        if TICKING {
            false
        } else {
            TICKING = true;
            true
        }
    });
    if !entered {
        return;
    }
    // Listings that were marked while a step used them and are idle now (no step runs between here and the loop).
    // Listings whose consumer did not poll for `EXPIRE_BLOCKS` are abandoned: the request is cancelled, the block freed, and the client's `poll` answers `E_LOST`.
    let now = p.blocks();
    locked(|jobs| {
        let mut i = 0;
        while i < MAX_LISTINGS {
            let l = LISTINGS[i];
            if !l.is_null() && (*l).dead && !(*l).busy {
                release(i);
            } else if !l.is_null() && !(*l).dead {
                if now.map_or(false, |now| now.wrapping_sub((*l).seen) >= EXPIRE_BLOCKS) {
                    let owner = (*l).owner as usize;
                    let ticket = (*l).ticket;
                    let _ = jobs.cancel(
                        Handle::from_id(INFO_ROWS[owner].handle),
                        Ticket::from_id(ticket),
                    );
                    INFO_ROWS[owner].expired = true;
                    INFO_ROWS[owner].notify = None;
                    INFO_ROWS[owner].context = null_mut();
                    kill(i);
                }
            }
            i += 1;
        }
    });
    let blocks = p.blocks();
    let start = blocks.unwrap_or(0);
    let mut steps = 0;
    loop {
        let work = locked(|jobs| match jobs.take_work() {
            Ok(Some(lease)) if READY[lease.owner] == 2 => Some(lease),
            Ok(Some(lease)) => {
                let _ = jobs.finish_work(lease, Outcome::Pending);
                None
            }
            Err(error) => {
                SCHED_ERROR = error;
                None
            }
            _ => None,
        });
        let worked = work.is_some();
        if let Some(lease) = work {
            // The listing of this ticket is busy for the step. A listing that is gone (retired or cancelled meanwhile) ends the request with an error.
            let slot = locked(|_| {
                let ticket = lease.ticket.id();
                let found = LISTINGS
                    .iter()
                    .position(|&l| !l.is_null() && (*l).ticket == ticket && !(*l).dead);
                if let Some(i) = found {
                    (*LISTINGS[i]).busy = true;
                }
                found
            });
            let outcome = match slot {
                Some(i) => match step(p, LISTINGS[i], &lease.request) {
                    Ok(value) => value,
                    Err(error) => Outcome::Error(error),
                },
                None => Outcome::Error(E_NOT_FOUND),
            };
            locked(|jobs| {
                let _ = jobs.finish_work(lease, outcome);
                if let Some(i) = slot {
                    (*LISTINGS[i]).busy = false;
                    // The state is not needed after the end or an error (the broker keeps that result).
                    if (*LISTINGS[i]).dead || matches!(outcome, Outcome::Done | Outcome::Error(_)) {
                        release(i);
                    }
                }
            });
            steps += 1;
        }
        // Capture callback AND context in the same serialization as lease validation.
        let event = locked(|jobs| {
            let lease = match jobs.take_event() {
                Ok(Some(value)) => value,
                Err(error) => {
                    SCHED_ERROR = error;
                    return None;
                }
                _ => return None,
            };
            let info = INFO_ROWS[lease.owner];
            if READY[lease.owner] != 2
                || info.handle != lease.handle.id()
                || info.ticket != lease.ticket.id()
            {
                let _ = jobs.finish_event(lease);
                return None;
            }
            touch(lease.ticket.id(), p.blocks());
            Some((lease, info.notify, info.context))
        });
        let called = event.is_some();
        if let Some((lease, notify, context)) = event {
            if let Some(call) = notify {
                let state = match lease.state {
                    EventState::Row => 1,
                    EventState::Done => 2,
                    EventState::Error(error) => error,
                };
                ModuleScope::run(
                    lease.owner,
                    crate::package::resident::dlog::PHASE_CALLBACK,
                    || call(lease.handle.id(), lease.ticket.id(), state, context),
                );
            }
            locked(|jobs| {
                let _ = jobs.finish_event(lease);
            });
        }
        if !worked && !called {
            break;
        }
        let spent = match p.blocks() {
            Some(now) => now.wrapping_sub(start) >= BUDGET_BLOCKS,
            None => steps >= FALLBACK_STEPS,
        };
        if spent || steps >= MAX_STEPS {
            break;
        }
    }
    locked(|_| {
        TICKING = false;
    });
}

#[cfg(test)]
mod tests;
