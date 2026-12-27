//! The optional part of a service that owns parameters (docs/design/parameter-access.md), the part `ParameterStore` of `service!`. The system package knows every parameter
//! a module declares; a service says only what the firmware calls one and what that row holds. It knows neither the rules of a write nor the page. The method runs in the
//! UI task, with the core the service reads its rows from.
use super::Status;
use crate::core_api::CoreApi;
use crate::parameter::{ParameterPlace, ParameterRange, RowCode, Track};

/// What a service that owns parameters offers.
pub trait ParameterStore<C: CoreApi>: Sized {
    /// The firmware's number (the `code` of its setter) of the row that holds the declared parameter `at`. `E_NOT_FOUND` when the service holds no row of it, or when
    /// `track`, one the gate admitted, has no such parameter (another machine is on it); `None`: of any track. `E_SET_NO_PROJECT` when the answer needs the
    /// track and there is no project yet. `range` comes in as the module declares it and goes out
    /// as the row holds it.
    fn row_code(
        &self,
        core: &C,
        at: &ParameterPlace,
        track: Option<Track>,
        range: &mut ParameterRange,
    ) -> Result<RowCode, Status>;
}
