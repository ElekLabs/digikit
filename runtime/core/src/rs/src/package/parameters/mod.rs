//! The parameter store in the system package (docs/design/parameter-access.md): `dkrt-parameters` over the running services, the firmware and the facts of each call.
//!
//! - `calls`: the C calls `dk_param_*`, and the one [`Parameters`](dkrt_parameters::Parameters) of the device.
//! - `firmware`: what the firmware gives the store (the parameter object and its value, the screen, the mode keys).

pub(crate) mod calls;
mod firmware;

pub(crate) use calls::{code_of, flush};
