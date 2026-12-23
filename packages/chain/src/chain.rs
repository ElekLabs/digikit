//! `Chain`: a device's stages, buses, sites and slots, checked once in `build`.

use crate::build_error::BuildError;
use crate::bus::{Bus, Layout};
use crate::reach::Reach;
use crate::route::Route;
use crate::site::Site;
use crate::slots::{MAX_SLOTS, Slots};
use crate::stage::Stage;

/// Most buses of a chain.
pub const MAX_BUSES: usize = 4;
/// Most stages of a chain.
pub const MAX_STAGES: usize = 8;
/// Most sites of a chain.
pub const MAX_SITES: usize = 8;

/// A device's signal chain. Immutable after [`Chain::build`], which is the only place the invariants are checked: unique ids, every
/// stage reads a bus an earlier stage wrote, every site is on an existing stage and sees a bus of it, a track site is on a lanes bus, and
/// the send rows fit the pool.
#[derive(Clone, Copy, Debug)]
pub struct Chain<'a> {
    frames: u16,
    buses: [Bus<'a>; MAX_BUSES],
    n_buses: usize,
    stages: [Stage<'a>; MAX_STAGES],
    n_stages: usize,
    sites: [Site<'a>; MAX_SITES],
    n_sites: usize,
    slots: Slots,
}

impl<'a> Chain<'a> {
    /// Check a table and make it a chain. `frames` is the block size in frames.
    pub fn build(
        frames: u16,
        buses: &[Bus<'a>],
        stages: &[Stage<'a>],
        sites: &[Site<'a>],
        slots: Slots,
    ) -> Result<Chain<'a>, BuildError<'a>> {
        use BuildError::*;
        if frames == 0 {
            return Err(NoFrames);
        }
        if buses.len() > MAX_BUSES {
            return Err(TooMany { kind: "bus" });
        }
        if stages.len() > MAX_STAGES {
            return Err(TooMany { kind: "stage" });
        }
        if sites.len() > MAX_SITES {
            return Err(TooMany { kind: "site" });
        }
        if slots.total() > MAX_SLOTS {
            return Err(TooManySlots);
        }
        if slots.limit(Route::Send) > slots.total() {
            return Err(SendExceedsTotal);
        }
        let mut chain = Chain {
            frames,
            buses: [Bus::EMPTY; MAX_BUSES],
            n_buses: buses.len(),
            stages: [Stage::EMPTY; MAX_STAGES],
            n_stages: stages.len(),
            sites: [Site::EMPTY; MAX_SITES],
            n_sites: sites.len(),
            slots,
        };
        chain.buses[..buses.len()].copy_from_slice(buses);
        chain.stages[..stages.len()].copy_from_slice(stages);
        chain.sites[..sites.len()].copy_from_slice(sites);
        chain.check()?;
        Ok(chain)
    }

    fn check(&self) -> Result<(), BuildError<'a>> {
        use BuildError::*;
        let buses = self.buses();
        let stages = self.stages();
        let sites = self.sites();
        for (i, b) in buses.iter().enumerate() {
            if buses[..i].iter().any(|o| o.id() == b.id()) {
                return Err(DuplicateId {
                    kind: "bus",
                    id: b.id(),
                });
            }
        }
        for (i, s) in stages.iter().enumerate() {
            if stages[..i].iter().any(|o| o.id() == s.id()) {
                return Err(DuplicateId {
                    kind: "stage",
                    id: s.id(),
                });
            }
        }
        for (i, s) in sites.iter().enumerate() {
            if sites[..i].iter().any(|o| o.id() == s.id()) {
                return Err(DuplicateId {
                    kind: "site",
                    id: s.id(),
                });
            }
        }
        let mut written = [false; MAX_BUSES];
        for s in stages {
            if let Some(read) = s.reads() {
                let at = self.bus_index(read).ok_or(UnknownBus {
                    by: s.id(),
                    bus: read,
                })?;
                if !written[at] {
                    return Err(ReadsUnwritten {
                        stage: s.id(),
                        bus: read,
                    });
                }
            }
            if let Some(write) = s.writes() {
                let at = self.bus_index(write).ok_or(UnknownBus {
                    by: s.id(),
                    bus: write,
                })?;
                written[at] = true;
            }
        }
        for site in sites {
            let stage = self.stage(site.stage()).ok_or(UnknownStage {
                site: site.id(),
                stage: site.stage(),
            })?;
            let bus = self.bus(site.bus()).ok_or(UnknownBus {
                by: site.id(),
                bus: site.bus(),
            })?;
            if stage.reads() != Some(site.bus()) && stage.writes() != Some(site.bus()) {
                return Err(SiteBusNotOnStage {
                    site: site.id(),
                    bus: site.bus(),
                });
            }
            if site.serves() == Route::Track && bus.layout() != Layout::Lanes {
                return Err(TrackSiteNotLanes { site: site.id() });
            }
        }
        Ok(())
    }

    fn bus_index(&self, id: &str) -> Option<usize> {
        self.buses().iter().position(|b| b.id() == id)
    }

    /// The block size in frames.
    pub fn frames(&self) -> u16 {
        self.frames
    }

    pub fn buses(&self) -> &[Bus<'a>] {
        &self.buses[..self.n_buses]
    }

    /// The stages in signal order.
    pub fn stages(&self) -> &[Stage<'a>] {
        &self.stages[..self.n_stages]
    }

    /// The sites in table order.
    pub fn sites(&self) -> &[Site<'a>] {
        &self.sites[..self.n_sites]
    }

    pub fn slots(&self) -> Slots {
        self.slots
    }

    pub fn bus(&self, id: &str) -> Option<&Bus<'a>> {
        self.buses().iter().find(|b| b.id() == id)
    }

    pub fn stage(&self, id: &str) -> Option<&Stage<'a>> {
        self.stages().iter().find(|s| s.id() == id)
    }

    /// The index in [`Chain::sites`] of the first site that serves `route`: table order is preference order.
    pub fn site_index_for(&self, route: Route) -> Option<usize> {
        self.sites().iter().position(|s| s.supports(route))
    }

    /// The first site that serves `route`.
    pub fn site_for(&self, route: Route) -> Option<&Site<'a>> {
        self.site_index_for(route).map(|i| &self.sites()[i])
    }

    /// What the route pick needs of this chain.
    pub fn reach(&self) -> Reach {
        Reach::new(self.routes(), self.slots)
    }

    /// The mask of the routes that have a site.
    pub fn routes(&self) -> u8 {
        self.sites().iter().fold(0, |m, s| m | s.serves().bit())
    }
}

#[cfg(test)]
mod tests;
