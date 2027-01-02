//! `MemoryPool`: the sample pool of a device whose DSP gives a range of its memory to samples. For its caller it is a repository: "give me
//! the sample of this file". It shares equal files, keeps released ones as a cache, and asks the sound memory for a region and a fill.
//! Nothing else resets the memory, so it never reports a lost storage. Every method runs on the UI task.
use super::catalogue::{Catalogue, Key, ENTRIES};
use super::loaded::{Loaded, LoadedFiles};
use super::overview::EntryOverviews;
use super::planes::Planes;
use super::source::SampleSource;
use crate::pool::file_storage::Done;
use core::ffi::CStr;
use core::mem::MaybeUninit;
use core::ptr::addr_of_mut;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::store_reader::{Lease, Sector, StoreReader};
use dkrt_sdk::sample::{native_header, HEADER_BYTES};
use dkrt_sdk::sample_tracks::{FileId, Handle};
use dkrt_sdk::{E_CONTRACT, E_FORMAT, E_LOST, E_NOMEM, E_NOT_FOUND, E_POOL, E_READ};
use dkrt_sound_memory::{Fault, Memory, Refused, Region, State};

/// `load`'s answers when it does not fail.
pub const LOADED: i32 = 0;
pub const QUEUED: i32 = 1;
/// Loads that may wait at once; each holds a store lease, and 8 of the store's leases stay free for the peak windows and others.
pub const REQUESTS: usize = 16;
const _: () = assert!(REQUESTS + 8 <= dkrt_sdk::STORE_LEASES);

struct Request {
    req: u32,
    entry: usize,
    region: Region,
    /// Order of arrival.
    age: u32,
    out: *mut Handle,
    /// Keeps the file as it is until the load ends: an upload cannot replace it, and no file takes its sectors.
    lease: Lease,
}

pub struct MemoryPool<M: Memory<Source = SampleSource>> {
    memory: M,
    catalogue: Catalogue,
    requests: [Option<Request>; REQUESTS],
    arrivals: u32,
    files: StoreReader,
    loaded: &'static LoadedFiles,
    overviews: &'static EntryOverviews,
}

impl<M: Memory<Source = SampleSource>> MemoryPool<M> {
    /// A pool over the memory that `memory` makes, made where it lives: it is too large for a task's stack. `false`, with `out`
    /// unmade, when there is no memory.
    pub fn init_in(
        out: &mut MaybeUninit<Self>,
        memory: impl FnOnce(&mut MaybeUninit<M>) -> bool,
        files: StoreReader,
        loaded: &'static LoadedFiles,
        overviews: &'static EntryOverviews,
    ) -> bool {
        let p = out.as_mut_ptr();
        // SAFETY: each field is written whole through its own pointer; a `MaybeUninit` may view an unmade field
        unsafe {
            if !memory(&mut *addr_of_mut!((*p).memory).cast::<MaybeUninit<M>>()) {
                return false;
            }
            Catalogue::init_in(&mut *addr_of_mut!((*p).catalogue).cast());
            let requests = addr_of_mut!((*p).requests).cast::<Option<Request>>();
            for i in 0..REQUESTS {
                requests.add(i).write(None);
            }
            addr_of_mut!((*p).arrivals).write(0);
            addr_of_mut!((*p).files).write(files);
            addr_of_mut!((*p).loaded).write(loaded);
            addr_of_mut!((*p).overviews).write(overviews);
        }
        true
    }

    /// As `init_in`, by value, for a host.
    pub fn new(
        memory: M,
        files: StoreReader,
        loaded: &'static LoadedFiles,
        overviews: &'static EntryOverviews,
    ) -> Self {
        let mut out = MaybeUninit::uninit();
        let make = |m: &mut MaybeUninit<M>| {
            m.write(memory);
            true
        };
        Self::init_in(&mut out, make, files, loaded, overviews);
        // SAFETY: made above: this memory is always there
        unsafe { out.assume_init() }
    }

    /// Load the file at `path` for request `req`; `out` is filled before `LOADED` is answered or `tick` reports the request done.
    ///
    /// # Safety
    /// `out` stays valid until the request is done.
    pub unsafe fn load(&mut self, req: u32, id: &FileId, path: &CStr, out: *mut Handle) -> i32 {
        let key = Key::of(id);
        // an equal sample that is ready or cached needs no file read and no fill
        if let Some(entry) = self.catalogue.share(key) {
            *out = self.catalogue.handle(entry);
            return LOADED;
        }
        let Some(slot) = self.requests.iter().position(Option::is_none) else {
            return E_CONTRACT;
        };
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
        if !self.catalogue.has_token() {
            return E_CONTRACT;
        }
        let planes = Planes { frames, channels };
        let region = match self.reserve(planes.bytes()) {
            Ok(region) => region,
            Err(code) => return code,
        };
        let Some(entry) = self.catalogue.add(region, planes, key) else {
            self.memory.release(region);
            return E_POOL;
        };
        // SAFETY: the entry is loading, so its overview is the source's until the fill has ended
        let source = unsafe { SampleSource::new(lease.file(), planes, self.overviews.at(entry)) };
        if self.memory.fill(region, source).is_err() {
            self.drop_entry(entry);
            return E_CONTRACT;
        }
        self.arrivals = self.arrivals.wrapping_add(1);
        self.requests[slot] = Some(Request {
            req,
            entry,
            region,
            age: self.arrivals,
            out,
            lease,
        });
        QUEUED
    }

    /// A region of `bytes` and room in the catalogue for it, dropping cached samples (the one released first goes first) until both fit.
    fn reserve(&mut self, bytes: u32) -> Result<Region, i32> {
        loop {
            if self.catalogue.free_entry().is_some() {
                match self.memory.reserve(bytes) {
                    Ok(region) => return Ok(region),
                    Err(Refused::Full) => {}
                    Err(Refused::TooLarge) => return Err(E_POOL),
                    Err(Refused::NoAnswer) => return Err(E_READ),
                    Err(Refused::Gone) => return Err(E_CONTRACT),
                }
            }
            let cached = self.catalogue.oldest_cached().ok_or(E_POOL)?;
            self.drop_entry(cached);
        }
    }

    fn drop_entry(&mut self, entry: usize) {
        let region = self.catalogue.remove(entry);
        self.memory.release(region);
    }

    /// Nobody waits for load `req` any more: its region is released. `tick` reports it once, with `E_LOST`, when the memory has let go
    /// of the file.
    pub fn cancel(&mut self, req: u32) {
        for r in self.requests.iter().flatten().filter(|r| r.req == req) {
            self.memory.release(r.region);
        }
    }

    pub fn release(&mut self, h: &Handle) {
        self.catalogue.release(h.id, h.token);
    }

    /// 0 while the handle's sample is in the memory, else `E_LOST`. A sample stays valid when the DSP stops answering later.
    pub fn check(&self, h: &Handle) -> i32 {
        if self.catalogue.current(h.id, h.token) {
            0
        } else {
            E_LOST
        }
    }

    /// Mono frames of the largest sample a load could be given now; cached samples count as room.
    pub fn free_frames(&self) -> u32 {
        let mut cached = [Region::default(); ENTRIES];
        self.memory.room(self.catalogue.cached(&mut cached)) / 2
    }

    /// The overview of a ready sample as native-endian `{min, max}` pairs; the number of pairs.
    pub fn peaks(&self, h: &Handle, out: &mut [u8]) -> i32 {
        if self.check(h) != 0 {
            return E_LOST;
        }
        // SAFETY: the entry is ready
        let columns = unsafe { self.overviews.ready(h.id as usize) }.columns(h.frames);
        if columns.is_empty() || out.len() < 4 * columns.len() {
            return E_CONTRACT;
        }
        for (to, pair) in out.as_chunks_mut::<4>().0.iter_mut().zip(columns) {
            to[..2].copy_from_slice(&pair[0].to_ne_bytes());
            to[2..].copy_from_slice(&pair[1].to_ne_bytes());
        }
        columns.len() as i32
    }

    /// One step, each UI pass: the memory moves on, and the oldest load that has ended is reported. Call again while it answers a load:
    /// the caller acts on each one outside the pool.
    pub fn tick<C: CoreApi>(&mut self, core: &C) -> Option<Done> {
        self.memory.tick(core);
        let mut oldest: Option<(usize, State, u32)> = None;
        for (i, r) in self.requests.iter().enumerate() {
            let Some(r) = r else { continue };
            let state = self.memory.state(r.region);
            let waited = self.arrivals.wrapping_sub(r.age);
            let ended = !matches!(state, State::Waiting | State::Filling);
            if ended && oldest.is_none_or(|(_, _, longest)| waited > longest) {
                oldest = Some((i, state, waited));
            }
        }
        let (slot, state, _) = oldest?;
        self.finish(slot, state)
    }

    /// End the request in `slot`: its entry is published or dropped, and its lease ends.
    fn finish(&mut self, slot: usize, state: State) -> Option<Done> {
        let r = self.requests[slot].take()?;
        let result = match state {
            State::Ready => {
                self.catalogue.publish(r.entry);
                let handle = self.catalogue.handle(r.entry);
                self.loaded.record(
                    r.entry,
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
            ended => {
                self.drop_entry(r.entry);
                match ended {
                    State::Failed(Fault::Rejected) => E_FORMAT,
                    State::Failed(_) => E_READ,
                    // released by `cancel`
                    _ => E_LOST,
                }
            }
        };
        Some(Done { req: r.req, result })
    }
}

#[cfg(test)]
mod tests;
