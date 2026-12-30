//! `Used`: the rows and cost taken so far.

use crate::chain::MAX_SITES;
use crate::placement::Placement;
use crate::route::Route;

/// What the placements made so far take: pool rows, rows per route and cost per site. The caller keeps one and tells it about each
/// placement it attaches and detaches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Used {
    rows: u8,
    by_route: [u8; 3],
    cost: [u32; MAX_SITES],
}

impl Used {
    pub const fn new() -> Used {
        Used {
            rows: 0,
            by_route: [0; 3],
            cost: [0; MAX_SITES],
        }
    }

    /// What is taken when the caller knows the rows (one bit each) and the rows on each route (`Route::wire` order), not the placements. The cost is zero.
    pub const fn counted(rows: u8, by_route: [u8; 3]) -> Used {
        Used {
            rows,
            by_route,
            cost: [0; MAX_SITES],
        }
    }

    /// Take a placement's row and cost.
    pub fn add(&mut self, p: &Placement) {
        self.rows |= 1 << p.row();
        self.by_route[p.route().wire() as usize] += 1;
        self.cost[p.site()] += p.cost();
    }

    /// Give a placement's row and cost back.
    pub fn remove(&mut self, p: &Placement) {
        self.rows &= !(1 << p.row());
        let n = &mut self.by_route[p.route().wire() as usize];
        *n = n.saturating_sub(1);
        self.cost[p.site()] = self.cost[p.site()].saturating_sub(p.cost());
    }

    /// The rows taken, one bit each.
    pub const fn rows(&self) -> u8 {
        self.rows
    }

    /// The number of rows taken.
    pub const fn total(&self) -> u8 {
        self.rows.count_ones() as u8
    }

    /// The number of rows on `route`.
    pub fn count(&self, route: Route) -> u8 {
        self.by_route[route.wire() as usize]
    }

    /// The cost charged to the site at `index`.
    pub fn cost_at(&self, index: usize) -> u32 {
        self.cost[index]
    }
}
