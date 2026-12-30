//! The read of one entry of a module's declaration tables.
use dkrt_sdk::{E_FORMAT, OK};

/// The status of a read of a declaration entry (`CoreApi::declared_*`): one the core could not give, as the module damaged it since its load, is `E_FORMAT`.
#[inline(always)]
pub fn given(status: i32) -> Result<(), i32> {
    if status == OK {
        Ok(())
    } else {
        Err(E_FORMAT)
    }
}
