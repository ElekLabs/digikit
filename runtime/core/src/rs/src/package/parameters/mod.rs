//! The parameter store in the system package (docs/design/parameter-access.md): `dkrt-parameters` over the running services, the firmware and the facts of each call.
//!
//! - `calls`: the C calls `dk_param_*`, and the one [`Parameters`](dkrt_parameters::Parameters) of the device.
//! - `firmware`: what the firmware gives the store (the parameter object and its value, the screen, the mode keys).

mod calls;
mod firmware;

pub(crate) use calls::{code_of, flush};
pub use calls::{
    dk_param_find, dk_param_get, dk_param_info, dk_param_next, dk_param_receive, dk_param_set,
    dk_param_turn,
};
