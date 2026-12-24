//! The routines of the five hooks of the stock project paths as assembler (`hooks.s`, the same code for both devices) and the record they write: `DKRT_PROJECT_PENDING`
//! (`dkrt_svc_project::HookRecord`, laid out as `Pending`). A hook only records; the tick of the owner (its `Tick` part) takes the record. A host build (the assembly test of the runtime runs the
//! declarations of `service!`) has an empty function for each entry, so that the entry addresses exist.
use dkrt_svc_project::{HookRecord, Pending};

#[cfg(target_arch = "m68k")]
use core::arch::global_asm;

#[cfg(target_arch = "m68k")]
global_asm!(include_str!("hooks.s"));

/// What the hooks wrote since the last tick.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub static DKRT_PROJECT_PENDING: HookRecord = HookRecord::new(Pending::new());
