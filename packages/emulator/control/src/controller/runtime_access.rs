//! Access to the runtime a request needs: the refusal when none is loaded.

use super::*;

pub(super) fn no_firmware<T>() -> Result<T, RpcError> {
    Err(RpcError::no_firmware())
}
