//! `Slots`: the effect row pool of a device.

use crate::route::Route;

/// Most rows a pool holds (a row is one bit of [`Used`](crate::Used)).
pub const MAX_SLOTS: u8 = 8;

/// The pool: `total` rows shared by every route, of which at most `send` run on a send bus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slots {
    total: u8,
    send: u8,
}

impl Slots {
    pub const fn new(total: u8, send: u8) -> Slots {
        Slots { total, send }
    }

    pub const fn total(&self) -> u8 {
        self.total
    }

    /// The most rows `route` may hold: the send limit for a send, the whole pool otherwise.
    pub const fn limit(&self, route: Route) -> u8 {
        match route {
            Route::Send => self.send,
            _ => self.total,
        }
    }

    /// Whether one more row fits when `used_in_route` rows hold `route` and `used_total` rows are taken.
    pub const fn fits(&self, route: Route, used_in_route: u8, used_total: u8) -> bool {
        used_total < self.total && used_in_route < self.limit(route)
    }
}
