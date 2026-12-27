//! The optional part of a service that owns parameters (docs/design/parameter-access.md), the part `ParameterStore` of `service!`. A service says which parameters it has
//! and what the firmware calls them; it knows neither the rules of a write nor the page. Every method runs in the UI task,
//! with the core the service reads its rows and its modules' declarations from.
use super::Status;
use crate::binding::TargetId;
use crate::core_api::CoreApi;
use crate::parameter::{ParameterInfo, Row, RowCode, Track};

/// What a service that owns parameters offers. `Row` is the service's own number of one of them.
pub trait ParameterStore<C: CoreApi>: Sized {
    /// The parameter `id`; `None` when the service has none of that id now.
    fn find(&self, core: &C, id: TargetId) -> Option<Row>;
    /// The id of the `index`th parameter, in an order that holds until a module loads or leaves; `None` past the last.
    fn id_at(&self, core: &C, index: u32) -> Option<TargetId>;
    /// Labels, range, default and scope of a row that `find` gave.
    fn info(&self, core: &C, row: Row) -> ParameterInfo;
    /// The firmware's number of the parameter on `track`, or why it has none there (another machine on the track). `track` is one the gate admitted.
    fn row_code(&self, core: &C, row: Row, track: Track) -> Result<RowCode, Status>;
}
