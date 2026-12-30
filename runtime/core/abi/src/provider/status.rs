/// The result of a service call: 0 or a negative load code of `dkrt_sdk` (`E_FORMAT`, `E_MISSING`, `E_CONTRACT`, ...). `Result<_, Status>` carries the code.
pub type Status = i32;

/// The C-shaped result of a thunk: 0 or the status of the refusal.
pub(crate) fn code(r: Result<(), Status>) -> i32 {
    match r {
        Ok(()) => dkrt_sdk::OK,
        Err(status) => status,
    }
}

/// What a caller of a resident call (`dkrt_service_query`, `dkrt_service_command`) sees of the result `r` of a provider's own code: `E_MISSING` is the loader's word for an absent provider or part, so
/// a provider that answers it means a missing item and says `E_NOT_FOUND`. The one rule of both calls.
pub fn callback_status(r: i32) -> i32 {
    if r == dkrt_sdk::E_MISSING {
        dkrt_sdk::E_NOT_FOUND
    } else {
        r
    }
}
