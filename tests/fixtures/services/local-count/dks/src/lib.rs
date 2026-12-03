//! The fixture service `local-count` as a service file: the `service!` call over the owner of the neutral crate. A host build (the assembly test of the runtime) has std; the file is `no_std` on
//! the ColdFire.
#![cfg_attr(target_arch = "m68k", no_std)]

use dkrt_fixture_local_count::LocalCount;
use dkrt_sdk::records::KINDS_LOCAL_COUNT;

dkrt_svc_rt::service!(
    LocalCount,
    "local-count",
    &KINDS_LOCAL_COUNT,
    parts = [Records],
    hooks = [],
    fills = []
);
