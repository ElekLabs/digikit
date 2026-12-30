//! `Refusal`: why the planner cannot place an effect.

/// A closed set of reasons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// None of the routes the effect allows has a site on this chain.
    NoSite,
    /// A route has a site but its rows are exhausted or the device offers none on it.
    NoSlot,
    /// The effect allows no known route.
    RouteNotAllowed,
    /// The site's budget cannot carry the effect.
    Budget,
}
