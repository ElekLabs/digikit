use crate::{ComponentAction, ComponentId};

/// What [`Focus::route`](crate::Focus::route) did with an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteResult {
    /// The focused component took the event; the action says what it did.
    HandledBy(ComponentId, ComponentAction),
    /// The component did not take it (or nothing has the focus): the module's own handler is next, then the view pool's defaults.
    Unhandled,
}
