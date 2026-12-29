//! The `sampler` service as a service file: the `service!` call over the owner of the crate `dkrt-svc-sampler`.
// a host build (the assembly test of the runtime) has std; the file is `no_std` on the ColdFire
#![cfg_attr(target_arch = "m68k", no_std)]
// `global_asm!` on ColdFire is an experimental architecture of the compiler; the interrupt's shim needs it
#![cfg_attr(target_arch = "m68k", feature(asm_experimental_arch))]

pub mod device;
pub mod hooks;

pub type Owner = dkrt_svc_sampler::Sampler<device::Volatile>;

dkrt_svc_rt::service!(
    Owner,
    "sampler",
    &[],
    parts = [Command, Tick],
    hooks = [],
    fills = []
);
