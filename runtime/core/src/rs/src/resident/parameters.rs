//! `ParameterFns`: the firmware functions themselves, with no code of ours between. A function the device's firmware does not have links as 0, which is `None`.
use dkrt_abi::resident::{Group, ParameterFns};

/// A function that only the device image has: a host test links none of them.
macro_rules! device_fn {
    ($f:path) => {{
        #[cfg(test)]
        {
            None
        }
        #[cfg(not(test))]
        {
            Some($f)
        }
    }};
}

pub(super) static FNS: Group<ParameterFns> = Group::new(ParameterFns {
    project: device_fn!(dkfw::project::singleton),
    object_of: device_fn!(dkfw::param::object_of),
    set_value: device_fn!(dkfw::param::set_value),
    key_down: device_fn!(dkfw::input::key_down),
    invalidate: device_fn!(dkfw::view::invalidate),
});
