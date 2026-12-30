//! `Wish`: what a module asked for.

use crate::route::Route;

/// An effect's request: the routes it may run on (a mask of [`Route::bit`]), its default, the route a setting saved and its cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wish {
    effect: u16,
    allowed: u8,
    default: Route,
    saved: Option<Route>,
    cost: u32,
}

impl Wish {
    pub const fn new(effect: u16, allowed: u8, default: Route) -> Wish {
        Wish {
            effect,
            allowed,
            default,
            saved: None,
            cost: 0,
        }
    }

    /// The route a setting saved, if any.
    pub const fn with_saved(self, saved: Option<Route>) -> Wish {
        Wish { saved, ..self }
    }

    /// The cost charged to the site's budget.
    pub const fn with_cost(self, cost: u32) -> Wish {
        Wish { cost, ..self }
    }

    pub const fn effect(&self) -> u16 {
        self.effect
    }

    pub const fn allowed(&self) -> u8 {
        self.allowed
    }

    pub const fn default_route(&self) -> Route {
        self.default
    }

    pub const fn saved(&self) -> Option<Route> {
        self.saved
    }

    pub const fn cost(&self) -> u32 {
        self.cost
    }
}
