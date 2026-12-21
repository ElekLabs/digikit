//! `Planner`: the pure decision of where an effect runs.

use crate::chain::Chain;
use crate::placement::Placement;
use crate::reach::Reach;
use crate::refusal::Refusal;
use crate::route::Route;
use crate::used::Used;
use crate::wish::Wish;

/// Stateless: every function takes the chain and what is in use.
pub struct Planner;

impl Planner {
    /// The routes of `allowed` (a mask) that the device can serve now: a site exists and the device offers rows on it.
    pub fn effective_routes(reach: &Reach, allowed: u8) -> u8 {
        Route::ALL
            .into_iter()
            .filter(|r| {
                r.in_mask(allowed) && r.in_mask(reach.routes()) && reach.slots().limit(*r) > 0
            })
            .fold(0, |m, r| m | r.bit())
    }

    /// The route of an effect. It is the saved one when the device can serve it and the module allows it, else the default, else the lowest-numbered route that can be
    /// served; a route with no free row is a refusal, never another route.
    pub fn route(reach: &Reach, wish: &Wish, used: &Used) -> Result<Route, Refusal> {
        let allowed = wish.allowed() & Route::ALL_BITS;
        if allowed == 0 {
            return Err(Refusal::RouteNotAllowed);
        }
        if allowed & reach.routes() == 0 {
            return Err(Refusal::NoSite);
        }
        let effective = Self::effective_routes(reach, allowed);
        if effective == 0 {
            return Err(Refusal::NoSlot);
        }
        let route = wish
            .saved()
            .filter(|r| r.in_mask(effective))
            .or(Some(wish.default_route()).filter(|r| r.in_mask(effective)))
            .or_else(|| Route::ALL.into_iter().find(|r| r.in_mask(effective)))
            .ok_or(Refusal::NoSlot)?;
        if !reach.slots().fits(route, used.count(route), used.total()) {
            return Err(Refusal::NoSlot);
        }
        Ok(route)
    }

    /// Place an effect: its route (`route`) and the lowest free row.
    pub fn place(chain: &Chain<'_>, wish: &Wish, used: &Used) -> Result<Placement, Refusal> {
        let route = Self::route(&chain.reach(), wish, used)?;
        let row = (0..chain.slots().total())
            .find(|r| used.rows() & (1 << r) == 0)
            .ok_or(Refusal::NoSlot)?;
        let site = chain.site_index_for(route).ok_or(Refusal::NoSite)?;
        if let Some(budget) = chain.sites()[site].budget()
            && used.cost_at(site).saturating_add(wish.cost()) > budget
        {
            return Err(Refusal::Budget);
        }
        Ok(Placement::new(
            wish.effect(),
            route,
            site as u8,
            row,
            wish.cost(),
        ))
    }

    /// Move a placement to another route: only the route and site change, the effect, row and cost stay.
    pub fn swap(
        chain: &Chain<'_>,
        placement: &Placement,
        route: Route,
    ) -> Result<Placement, Refusal> {
        let site = chain.site_index_for(route).ok_or(Refusal::NoSite)?;
        if chain.slots().limit(route) == 0 {
            return Err(Refusal::NoSlot);
        }
        Ok(placement.with_route(route, site as u8))
    }
}

#[cfg(test)]
mod tests;
