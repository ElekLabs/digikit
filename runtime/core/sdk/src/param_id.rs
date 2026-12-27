//! The C struct `dk_param_id` of <dk/platform/parameters.h>, which the `dk_param_*` imports pass by value: the generated signatures name it.

/// A parameter of a loaded module: the numbers of its module id and its own id (`dkrt_abi::binding::TargetId`, in the same layout).
#[allow(non_camel_case_types)]
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct dk_param_id {
    pub module: u32,
    pub item: u32,
}
