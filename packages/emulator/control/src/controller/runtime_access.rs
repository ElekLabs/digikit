//! Access to the runtime a request needs: the refusal when none is loaded.

use super::*;

pub(super) fn no_firmware<T>() -> Result<T, RpcError> {
    Err(RpcError::no_firmware())
}

impl Controller {
    pub(super) fn with_runtime<T>(
        &mut self,
        action: impl FnOnce(&mut Runtime) -> Result<T, RpcError>,
    ) -> Result<T, RpcError> {
        match self.engine.runtime.as_mut() {
            Some(runtime) => action(runtime),
            None => no_firmware(),
        }
    }
}
