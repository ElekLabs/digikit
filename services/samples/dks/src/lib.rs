//! The `samples` service as a service file (`services/samples.dks`): the crate `dkrt-svc-samples` over the `dkc_*` imports, the nine `dk_sample_pool_*` exports
//! (`exports.rs`, listed in `gen_exports.rs`) and the two pool event slots the sample-pool adapter calls (`pool_done`, `pool_lost`). The adapter's calls come from its table `sample_pool_info`
//! (`Pool::from_info`), or from the file's own DDR pool (`ddr.rs`, the DN2 object); the file has no ColdFire hook (docs/plans/runtime-slimming.md, RS-S).
// a host build (the assembly test of the runtime) has std; the file is `no_std` on the ColdFire
#![cfg_attr(target_arch = "m68k", no_std)]

#[rustfmt::skip]
mod gen_exports;
#[cfg(feature = "ddr-pool")]
mod ddr;
pub mod exports;

pub use exports::Owner;

// The DN2 object (`ddr-pool`) has no stock adapter and so no slot to fill: a file declares only what its header table lists.
#[cfg(not(feature = "ddr-pool"))]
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

#[cfg(feature = "ddr-pool")]
dkrt_svc_rt::service!(
    Owner,
    "samples",
    &[],
    parts = [Dsp, Tick, Reentry],
    hooks = [],
    fills = [],
    exports = gen_exports::exports()
);
