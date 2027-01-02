//! The `samples` service as a service file (`services/samples.dks`): the crate `dkrt-svc-samples` over the `dkc_*` imports, the nine `dk_sample_pool_*` exports
//! (`exports.rs`, listed in `gen_exports.rs`) and the two pool event slots the stock sample-pool adapter calls (`pool_done`, `pool_lost`). The stock adapter's calls come from its table
//! `sample_pool_info` (`StockPool::from_info`); the DN2 object has the pool over sound memory (`sound.rs`, `memory_pool.rs`). The file has no ColdFire hook (docs/plans/runtime-slimming.md, RS-S).
// a host build (the assembly test of the runtime) has std; the file is `no_std` on the ColdFire
#![cfg_attr(target_arch = "m68k", no_std)]

#[rustfmt::skip]
mod gen_exports;
#[cfg(feature = "sound-memory")]
mod board;
pub mod exports;
#[cfg(feature = "sound-memory")]
mod memory_pool;
#[cfg(feature = "sound-memory")]
mod sound;

pub use exports::Owner;

// The DN2 object (`sound-memory`) has no stock adapter and so no slot to fill: a file declares only what its header table lists.
#[cfg(not(feature = "sound-memory"))]
dkrt_svc_rt::service!(
    Owner,
    "samples",
    // the service owns no record kind of the `register` section
    &[],
    parts = [Dsp, Tick, Reentry],
    hooks = [],
    fills = [
        ("pool_done", exports::pool_done_fill, sample_pool = "stock"),
        ("pool_lost", exports::pool_lost_fill, sample_pool = "stock")
    ],
    exports = gen_exports::exports()
);

#[cfg(feature = "sound-memory")]
dkrt_svc_rt::service!(
    Owner,
    "samples",
    &[],
    parts = [Dsp, Tick, Reentry],
    hooks = [],
    fills = [],
    exports = gen_exports::exports()
);
