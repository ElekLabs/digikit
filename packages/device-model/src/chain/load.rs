//! The loader of the `[chain]` table of a device file (std only).

use super::build_error::BuildError;
use super::bus::{Bus, Format, Layout};
use super::chain::Chain;
use super::cost_group::{CostGroup, CostShare, check_cost_groups};
use super::route::Route;
use super::site::{Context, Site};
use super::slots::Slots;
use super::stage::{Cpu, Stage};
use serde::Deserialize;
use std::fmt;

/// Why a chain file did not load.
#[derive(Debug)]
pub enum LoadError {
    /// The file or the table is not valid TOML of the expected shape.
    Toml(String),
    /// A word that is not in its closed set (`what` names the key).
    Word { what: &'static str, value: String },
    /// The table is not a chain.
    Build(String),
    /// The file has no `[chain]` table.
    NoChain,
    /// The cost groups of the stages are not a partition ([`check_cost_groups`]).
    CostGroups(String),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Toml(e) => write!(f, "[chain]: {e}"),
            LoadError::Word { what, value } => {
                write!(f, "[chain]: {what} \"{value}\" is not known")
            }
            LoadError::Build(e) => write!(f, "[chain]: {e}"),
            LoadError::NoChain => write!(f, "no [chain] table"),
            LoadError::CostGroups(e) => write!(f, "[chain] cost groups: {e}"),
        }
    }
}

impl std::error::Error for LoadError {}

#[derive(Deserialize)]
struct File {
    chain: Option<Table>,
    #[serde(default)]
    topology: crate::topology::Table,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    frames: u16,
    #[serde(default)]
    bus: Vec<BusRow>,
    #[serde(default)]
    stage: Vec<StageRow>,
    #[serde(default)]
    site: Vec<SiteRow>,
    slots: SlotsRow,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BusRow {
    id: String,
    format: String,
    layout: String,
    channels: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StageRow {
    id: String,
    cpu: String,
    reads: Option<String>,
    writes: Option<String>,
    /// A stage that only holds cost groups (the stage profile): the planner does not see it.
    #[serde(default)]
    cost_only: bool,
    #[serde(default)]
    cost_group: Vec<CostGroupRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CostGroupRow {
    id: String,
    fns: Vec<String>,
    /// The nodes of `[[topology.node]]` that the functions run for, or else `outside`.
    nodes: Option<Vec<String>>,
    /// Why the group is no step of the sound.
    outside: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SiteRow {
    id: String,
    stage: String,
    anchor: String,
    serves: String,
    context: String,
    bus: String,
    budget: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SlotsRow {
    total: u8,
    send: u8,
}

fn word<T>(
    what: &'static str,
    value: &str,
    from: impl Fn(&str) -> Option<T>,
) -> Result<T, LoadError> {
    from(value).ok_or_else(|| LoadError::Word {
        what,
        value: value.to_string(),
    })
}

/// The `[chain]` table of one chain file, read and with its words resolved; [`ChainData::chain`] checks it.
#[derive(Debug)]
pub struct ChainData {
    frames: u16,
    buses: Vec<OwnedBus>,
    stages: Vec<OwnedStage>,
    sites: Vec<OwnedSite>,
    slots: Slots,
    cost_groups: Vec<OwnedCostGroup>,
}

#[derive(Debug)]
struct OwnedBus(String, Format, Layout, u8);
#[derive(Debug)]
struct OwnedStage(String, Cpu, Option<String>, Option<String>);
#[derive(Debug)]
struct OwnedCostGroup(String, String, Vec<String>, OwnedShare);
#[derive(Debug)]
enum OwnedShare {
    Nodes(Vec<String>),
    Outside(String),
}
#[derive(Debug)]
struct OwnedSite(String, String, String, Route, Context, String, Option<u32>);

impl ChainData {
    /// Read a chain file (`devices/<stem>-chain.toml`). A file without a `[chain]` table is an error, never an empty chain.
    pub fn from_chain_toml(text: &str) -> Result<ChainData, LoadError> {
        let file: File = toml::from_str(text).map_err(|e| LoadError::Toml(e.to_string()))?;
        let Some(t) = file.chain else {
            return Err(LoadError::NoChain);
        };
        let mut buses = vec![];
        for b in t.bus {
            buses.push(OwnedBus(
                b.id,
                word("bus format", &b.format, Format::from_name)?,
                word("bus layout", &b.layout, Layout::from_name)?,
                b.channels,
            ));
        }
        let mut stages = vec![];
        let mut cost_groups = vec![];
        for s in t.stage {
            for g in s.cost_group {
                let refuse = |why: &str| LoadError::CostGroups(format!("{}.{}: {why}", s.id, g.id));
                let share = match (g.nodes, g.outside) {
                    (Some(nodes), None) if !nodes.is_empty() => {
                        if let Some(id) = nodes.iter().find(|id| !file.topology.has(id)) {
                            return Err(refuse(&format!("{id} is no node of [[topology.node]]")));
                        }
                        OwnedShare::Nodes(nodes)
                    }
                    (None, Some(why)) if !why.is_empty() => OwnedShare::Outside(why),
                    _ => return Err(refuse("say nodes = [..] or outside = \"reason\"")),
                };
                cost_groups.push(OwnedCostGroup(s.id.clone(), g.id, g.fns, share));
            }
            if s.cost_only {
                continue;
            }
            stages.push(OwnedStage(
                s.id,
                word("stage cpu", &s.cpu, Cpu::from_name)?,
                s.reads,
                s.writes,
            ));
        }
        let mut sites = vec![];
        for s in t.site {
            sites.push(OwnedSite(
                s.id,
                s.stage,
                s.anchor,
                word("site serves", &s.serves, Route::from_name)?,
                word("site context", &s.context, Context::from_name)?,
                s.bus,
                s.budget,
            ));
        }
        let data = ChainData {
            frames: t.frames,
            buses,
            stages,
            sites,
            slots: Slots::new(t.slots.total, t.slots.send),
            cost_groups,
        };
        check_cost_groups(&data.cost_groups())
            .map_err(|e| LoadError::CostGroups(format!("{e:?}")))?;
        data.chain()?;
        Ok(data)
    }

    /// The cost groups of the stages, in file order (the stage profile, docs/design/stage-profile.md). The planner does not read them.
    pub fn cost_groups(&self) -> Vec<CostGroup<'_, String>> {
        self.cost_groups
            .iter()
            .map(|g| CostGroup::new(&g.0, &g.1, &g.2))
            .collect()
    }

    /// What the cost of each of [`ChainData::cost_groups`] belongs to, in the same order.
    pub fn cost_shares(&self) -> Vec<CostShare<'_, String>> {
        self.cost_groups
            .iter()
            .map(|g| match &g.3 {
                OwnedShare::Nodes(nodes) => CostShare::Nodes(nodes),
                OwnedShare::Outside(why) => CostShare::Outside(why),
            })
            .collect()
    }

    /// Check the table and make the chain, which borrows its words from this value.
    pub fn chain(&self) -> Result<Chain<'_>, LoadError> {
        let buses: Vec<Bus<'_>> = self
            .buses
            .iter()
            .map(|b| Bus::new(&b.0, b.1, b.2, b.3))
            .collect();
        let stages: Vec<Stage<'_>> = self
            .stages
            .iter()
            .map(|s| Stage::new(&s.0, s.1, s.2.as_deref(), s.3.as_deref()))
            .collect();
        let sites: Vec<Site<'_>> = self
            .sites
            .iter()
            .map(|s| Site::new(&s.0, &s.1, &s.2, s.3, s.4, &s.5, s.6))
            .collect();
        Chain::build(self.frames, &buses, &stages, &sites, self.slots)
            .map_err(|e: BuildError<'_>| LoadError::Build(format!("{e:?}")))
    }
}

#[cfg(test)]
mod tests;
