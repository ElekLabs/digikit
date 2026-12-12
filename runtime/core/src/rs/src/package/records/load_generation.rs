//! The load generation of each record: how many files the record has taken. A record is reused (a module unloads and another loads into its slot, or a file is loaded again), and
//! code that was handed out for the earlier file, such as a callback a service holds, must not run as the new one. The loader bumps the generation each time a file is placed in
//! the record; whoever keeps something of a module reads it at that time (`CoreApi::load_generation`) and the core compares it again before it runs that module's code.
//!
//! A generation is a `u16` that wraps: after 65536 loads into one record a stale holder would match again. A holder lives as long as its module is loaded, so that needs 65536
//! loads of the record between the holder's capture and its call without the holder dropping at `detach`.
use core::ptr::addr_of_mut;
use dkrt_abi::REC_MAX;

static mut GENERATIONS: [u16; REC_MAX] = [0; REC_MAX];

/// A file is placed in record `rec`: the generation of every earlier holder is stale. Only the loader calls this, before the file's `init` runs.
pub unsafe fn bump(rec: usize) {
    let g = &mut (*addr_of_mut!(GENERATIONS))[rec];
    *g = g.wrapping_add(1);
}

/// The generation of the file in `owner` (a record index + 1); 0 for owner 0 or one past the records.
pub unsafe fn of(owner: u8) -> u16 {
    (*addr_of_mut!(GENERATIONS))
        .get(usize::from(owner).wrapping_sub(1))
        .copied()
        .unwrap_or(0)
}

#[cfg(test)]
mod tests;
