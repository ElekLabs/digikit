//! `Reach`: what the route pick needs of a chain.

use crate::slots::Slots;

/// The routes a device can serve (a mask of [`Route::bit`](crate::Route::bit)) and its row pool. A chain gives one ([`Chain::reach`](crate::Chain::reach)); a caller that
/// knows only these two facts makes one with [`Reach::new`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reach {
    routes: u8,
    slots: Slots,
}

impl Reach {
    pub const fn new(routes: u8, slots: Slots) -> Reach {
        Reach { routes, slots }
    }

    /// The mask of the routes that have a site.
    pub const fn routes(&self) -> u8 {
        self.routes
    }

    pub const fn slots(&self) -> Slots {
        self.slots
    }
}
