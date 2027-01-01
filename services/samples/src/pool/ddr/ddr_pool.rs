//! `DdrPool`: the sample backing of a device whose DSP gives a DDR range to samples (the calls of `dkrt_pool.h`). It shares equal files,
//! keeps released ones as a cache, queues loads and runs one at a time on the worker task. Nothing else resets the range, so it never
//! reports a lost backing. Every method runs on the UI task.
use super::allocator::{Allocator, Full};
use super::job::{Order, TransferJob};
use super::loaded::{Loaded, LoadedFiles};
use super::transfer::{Dsp, Failed};
use core::ffi::CStr;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::store_reader::{Lease, Sector, StoreReader};
use dkrt_sdk::sample::{native_header, HEADER_BYTES};
use dkrt_sdk::sample_tracks::{FileId, Handle, ID_HASH_VALID};
use dkrt_sdk::{E_CONTRACT, E_FORMAT, E_LOST, E_NOMEM, E_NOT_FOUND, E_POOL, E_READ};

/// `dkpool_load`'s answers when it does not fail.
pub const LOADED: i32 = 0;
pub const QUEUED: i32 = 1;
/// Loads that may wait at once; each holds a store lease, and 8 of the store's leases stay free for the peak windows and others.
pub const REQUESTS: usize = 16;
const _: () = assert!(REQUESTS + 8 <= dkrt_sdk::STORE_LEASES);

struct Request {
    req: u32,
    block: usize,
    /// Order of arrival.
    age: u32,
    /// Its pages are being sent.
    active: bool,
    cancelled: bool,
    out: *mut Handle,
    /// Keeps the file as it is until the load ends: an upload cannot replace it, and no file takes its sectors.
    lease: Lease,
}

/// A finished load, for `pool_done`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Done {
    pub req: u32,
    pub result: i32,
}

pub struct DdrPool<D: Dsp + 'static> {
    pages: Allocator,
    requests: [Option<Request>; REQUESTS],
    arrivals: u32,
    /// The receiver reported that it is dead: no load works until a boot.
    dead: bool,
    files: StoreReader,
    job: &'static TransferJob<D>,
    loaded: &'static LoadedFiles,
}

impl<D: Dsp + 'static> DdrPool<D> {
    /// A pool over the range `[base, base + bytes)`; `None` when the range is not usable.
    pub fn new(
        base: u32,
        bytes: u32,
        files: StoreReader,
        job: &'static TransferJob<D>,
        loaded: &'static LoadedFiles,
    ) -> Option<Self> {
        let mut pages = Allocator::empty();
        if !pages.init(base, bytes) {
            return None;
        }
        Some(DdrPool {
            pages,
            requests: [const { None }; REQUESTS],
            arrivals: 0,
            dead: false,
            files,
            job,
            loaded,
        })
    }

    /// Load the file at `path` for request `req`; `out` is filled before `LOADED` is answered or `tick` reports the request done.
    ///
    /// # Safety
    /// `out` stays valid until the request is done.
    pub unsafe fn load(&mut self, req: u32, id: &FileId, path: &CStr, out: *mut Handle) -> i32 {
        let hashed = id.flags & ID_HASH_VALID != 0 && id.hash_kind != 0;
        // an equal sample that is ready or cached needs no file read and no transfer
        if let Some(block) = self.pages.share(id, hashed) {
            *out = self.pages.handle(block);
            return LOADED;
        }
        let Some(slot) = self.requests.iter().position(Option::is_none) else {
            return E_CONTRACT;
        };
        if self.dead {
            return E_READ;
        }
        let lease = match self.files.lease(path) {
            Ok(lease) => lease,
            Err(E_NOT_FOUND) => return E_NOT_FOUND,
            Err(E_NOMEM) => return E_POOL,
            Err(_) => return E_READ,
        };
        let mut header = Sector::zeroed();
        if (lease.size() as usize) < HEADER_BYTES || lease.read(0, &mut header).is_err() {
            return E_READ;
        }
        let Ok((frames, channels)) = native_header(header.bytes(), lease.size()) else {
            return E_FORMAT;
        };
        let block = match self.pages.reserve(frames, channels, id, hashed) {
            Ok(block) => block,
            Err(Full::Space) => return E_POOL,
            Err(Full::Tokens) => return E_CONTRACT,
        };
        self.arrivals = self.arrivals.wrapping_add(1);
        self.requests[slot] = Some(Request {
            req,
            block,
            age: self.arrivals,
            active: false,
            cancelled: false,
            out,
            lease,
        });
        QUEUED
    }

    /// Nobody waits for load `req` any more: a load that has not started is dropped at the next tick; one that runs sends no further page
    /// once its page in flight is settled. `tick` reports it once, with `E_LOST`.
    pub fn cancel(&mut self, req: u32) {
        for r in self.requests.iter_mut().flatten().filter(|r| r.req == req) {
            r.cancelled = true;
            if r.active {
                self.job.cancel();
            }
        }
    }

    pub fn release(&mut self, h: &Handle) {
        self.pages.release(h.id, h.token);
    }

    /// 0 while the handle's sample is in the range, else `E_LOST`. A sample stays valid when the link died later: only loads need it.
    pub fn check(&self, h: &Handle) -> i32 {
        if self.pages.current(h.id, h.token) {
            0
        } else {
            E_LOST
        }
    }

    pub fn free_frames(&self) -> u32 {
        self.pages.free_frames()
    }

    /// The overview of a ready sample as native-endian `{min, max}` pairs; the number of pairs.
    pub fn peaks(&self, h: &Handle, out: &mut [u8]) -> i32 {
        if self.check(h) != 0 {
            return E_LOST;
        }
        // SAFETY: the block is ready
        let columns = unsafe { self.job.overview(h.id as usize) }.columns(h.frames);
        if columns.is_empty() || out.len() < 4 * columns.len() {
            return E_CONTRACT;
        }
        for (to, pair) in out.as_chunks_mut::<4>().0.iter_mut().zip(columns) {
            to[..2].copy_from_slice(&pair[0].to_ne_bytes());
            to[2..].copy_from_slice(&pair[1].to_ne_bytes());
        }
        columns.len() as i32
    }

    /// One step, each UI pass: a finished load is reported, else the oldest waiting one starts. Call again while it answers a load: the
    /// caller acts on each one outside the pool.
    pub fn tick<C: CoreApi>(&mut self, core: &C) -> Option<Done> {
        if let Some(result) = self.job.take() {
            if let Some(slot) = self.find(|r| r.active) {
                return self.finish(slot, result);
            }
        }
        if !self.job.idle() || self.find(|r| r.active).is_some() {
            return None;
        }
        let now = self.arrivals;
        let slot = (0..REQUESTS)
            .filter_map(|i| self.requests[i].as_ref().map(|r| (i, r)))
            .max_by_key(|(_, r)| now.wrapping_sub(r.age))
            .map(|(i, _)| i)?;
        let r = self.requests[slot].as_mut()?;
        if r.cancelled {
            return self.finish(slot, Err(Failed::Cancelled));
        }
        r.active = true;
        let order = Order {
            file: r.lease.file(),
            layout: self.pages.layout(r.block),
            block: r.block,
        };
        if self.job.post(core, order) {
            None
        } else {
            self.finish(slot, Err(Failed::Read))
        }
    }

    fn find(&self, which: impl Fn(&Request) -> bool) -> Option<usize> {
        self.requests
            .iter()
            .position(|r| r.as_ref().is_some_and(&which))
    }

    /// End the request in `slot`: its block is published or freed, and its lease ends.
    fn finish(&mut self, slot: usize, result: Result<(), Failed>) -> Option<Done> {
        let r = self.requests[slot].take()?;
        let code = match result {
            Ok(()) => {
                self.pages.publish(r.block);
                let handle = self.pages.handle(r.block);
                self.loaded.record(
                    r.block,
                    Loaded {
                        frames: handle.frames,
                        channels: handle.channels,
                        size: r.lease.size(),
                        hash: r.lease.hash(),
                    },
                );
                // SAFETY: `load`'s caller keeps `out` until the request is done
                unsafe { *r.out = handle };
                0
            }
            Err(failed) => {
                self.pages.abort(r.block);
                self.dead |= failed == Failed::Dead;
                match failed {
                    _ if r.cancelled => E_LOST,
                    Failed::Cancelled => E_LOST,
                    Failed::Rejected => E_FORMAT,
                    Failed::Read | Failed::Dead => E_READ,
                }
            }
        };
        Some(Done {
            req: r.req,
            result: code,
        })
    }
}

#[cfg(test)]
mod tests;
