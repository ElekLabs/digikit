//! `ParameterFns`: the firmware functions themselves, with no code of ours between (`platform::PARAMETER_FNS`).
use crate::platform::PARAMETER_FNS;
use dkrt_abi::resident::{Group, ParameterFns};

pub(super) static FNS: Group<ParameterFns> = Group::new(PARAMETER_FNS);
