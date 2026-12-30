//! The `__NAME__` service as a service file: the `service!` call. It takes no hook or fill; its one export is the resident query of the `Query` part.
// a host build (the contract test) has std; the file is `no_std` on the ColdFire
#![cfg_attr(target_arch = "m68k", no_std)]

use dkrt_sdk::records::KINDS___UPPER__;
use dkrt_svc___NAME__::__CAMEL__;

dkrt_svc_rt::service!(
    __CAMEL__,
    "__NAME__",
    &KINDS___UPPER__,
    parts = [Records, Query],
    hooks = [],
    fills = []
);
