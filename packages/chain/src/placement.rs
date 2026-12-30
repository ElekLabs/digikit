//! `Placement`: one decided attachment.

use crate::route::Route;

/// An effect attached to a route at a site, on a row. A value: only [`Planner`](crate::Planner) makes one, so it is valid for the chain
/// it was planned on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    effect: u16,
    route: Route,
    site: u8,
    row: u8,
    cost: u32,
}

impl Placement {
    pub(crate) const fn new(effect: u16, route: Route, site: u8, row: u8, cost: u32) -> Placement {
        Placement {
            effect,
            route,
            site,
            row,
            cost,
        }
    }

    pub const fn effect(&self) -> u16 {
        self.effect
    }

    pub const fn route(&self) -> Route {
        self.route
    }

    /// The index of the site in [`Chain::sites`](crate::Chain::sites).
    pub const fn site(&self) -> usize {
        self.site as usize
    }

    /// The pool row.
    pub const fn row(&self) -> u8 {
        self.row
    }

    pub const fn cost(&self) -> u32 {
        self.cost
    }

    /// The same placement on another route and site: the effect, row and cost are unchanged.
    pub(crate) const fn with_route(self, route: Route, site: u8) -> Placement {
        Placement {
            route,
            site,
            ..self
        }
    }
}
