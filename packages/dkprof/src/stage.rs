//! The stage profile: the self counts of a SHARC series added up per part of a stage of the signal path (docs/design/stage-profile.md).
//!
//! The parts come from `[[chain.stage.cost_group]]` of the device's chain file (`dkdevice-model`): each lists anchors (names of `ports/fw/dsp/stage.toml`).
//! An anchor of that file covers a whole function, so a count at any address inside it belongs to its part. This is the one place that adds
//! counts up per stage: the CLI and the workbench get the rows from `dkprof.wasm`. The callers pass the text of the chain file and of the
//! port's `dsp/stage` file; this module reads both (`dkdevice-model`, `dkports`), so no caller parses either format.

use crate::calibrate::Calibration;
use dkdevice_model::chain::{ChainData, CostGroup, CostShare, check_cost_groups};
use dkports::Anchor;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One part of the chain file.
#[derive(Clone, Debug, PartialEq)]
pub struct PartRow {
    pub stage: String,
    pub id: String,
    pub fns: Vec<String>,
    /// The nodes of the topology that share this sum.
    pub nodes: Vec<String>,
    /// Why the part is in no node.
    pub outside: Option<String>,
}

/// The parts of a device and the anchors its image resolves, read.
#[derive(Clone, Debug, Default)]
pub struct StageParts {
    pub parts: Vec<PartRow>,
    pub anchors: Vec<Anchor>,
}

/// What a caller gives for the stage table: the texts of two files, or the reason it has none. The caller reads no format.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct StageInput {
    /// The device, named in a reason.
    pub device: String,
    /// A reason the caller already knows the texts cannot be had (no such device, no firmware with this hash).
    #[serde(default)]
    pub unavailable: Option<String>,
    /// `devices/<stem>-chain.toml`; `None` when the device has no chain file.
    #[serde(default)]
    pub chain: Option<String>,
    /// The `dsp/stage` file of the port of the image (or the whole port); `None` when the port has none.
    #[serde(default)]
    pub port: Option<String>,
}

impl StageInput {
    /// Read both files. The error is the reason the report has no stage table.
    pub fn read(&self) -> Result<StageParts, String> {
        if let Some(why) = &self.unavailable {
            return Err(why.clone());
        }
        let d = &self.device;
        let chain = self
            .chain
            .as_deref()
            .ok_or_else(|| format!("no chain file for {d}"))?;
        let port = self
            .port
            .as_deref()
            .ok_or_else(|| format!("no dsp/stage port file for {d}"))?;
        let data =
            ChainData::from_chain_toml(chain).map_err(|e| format!("chain file of {d}: {e}"))?;
        let anchors =
            dkports::anchors_of(port).map_err(|e| format!("dsp/stage port file of {d}: {e}"))?;
        let parts = data
            .cost_groups()
            .iter()
            .zip(data.cost_shares())
            .map(|(p, share)| {
                let (nodes, outside) = match share {
                    CostShare::Nodes(nodes) => (nodes.to_vec(), None),
                    CostShare::Outside(why) => (vec![], Some(why.to_string())),
                };
                PartRow {
                    stage: p.stage().to_string(),
                    id: p.id().to_string(),
                    fns: p.fns().to_vec(),
                    nodes,
                    outside,
                }
            })
            .collect();
        Ok(StageParts { parts, anchors })
    }

    /// The table of the input, or the reason there is none (an anchor the image does not resolve names the anchor and the device).
    pub fn table(&self) -> Result<StageTable, String> {
        StageTable::new(&self.read()?).map_err(|e| format!("{e} ({})", self.device))
    }
}

/// The address ranges of every part of a device, ready to take counts.
#[derive(Clone, Debug, PartialEq)]
pub struct StageTable {
    /// The parts in table order, without their functions.
    parts: Vec<PartRow>,
    /// `(start, end, part)` sorted by start, ends exclusive; no two overlap.
    ranges: Vec<(u64, u64, usize)>,
}

impl StageTable {
    /// Check the parts with the rule of the chain file and resolve each function name to its range. An anchor name the image does not
    /// resolve, or two ranges that overlap, is refused: a part must not name what the profile cannot place.
    pub fn new(input: &StageParts) -> Result<StageTable, String> {
        let parts: Vec<CostGroup<'_, String>> = input
            .parts
            .iter()
            .map(|p| CostGroup::new(&p.stage, &p.id, &p.fns))
            .collect();
        check_cost_groups(&parts).map_err(|e| format!("stage parts: {e:?}"))?;
        let by_name: BTreeMap<&str, &Anchor> =
            input.anchors.iter().map(|a| (a.name.as_str(), a)).collect();
        let mut ranges = vec![];
        for (i, p) in parts.iter().enumerate() {
            for f in p.fns() {
                let a = by_name.get(f.as_str()).ok_or_else(|| {
                    format!(
                        "stage parts: {}.{} names {f}, which the image does not resolve",
                        p.stage(),
                        p.id()
                    )
                })?;
                let pm = a.pm.ok_or_else(|| {
                    format!("stage parts: anchor {f} has no pm (it is not SHARC code)")
                })?;
                ranges.push((pm, pm + a.len / 2, i));
            }
        }
        ranges.sort();
        if let Some(w) = ranges.windows(2).find(|w| w[1].0 < w[0].1) {
            let name = |pm: u64| {
                input
                    .anchors
                    .iter()
                    .find(|a| a.pm == Some(pm))
                    .map_or("?", |a| a.name.as_str())
            };
            return Err(format!(
                "stage parts: {} and {} overlap",
                name(w[0].0),
                name(w[1].0)
            ));
        }
        Ok(StageTable {
            parts: input
                .parts
                .iter()
                .map(|p| PartRow {
                    fns: vec![],
                    ..p.clone()
                })
                .collect(),
            ranges,
        })
    }

    fn part_of(&self, addr: u64) -> Option<usize> {
        let i = self.ranges.partition_point(|r| r.0 <= addr);
        let (_, end, part) = *self.ranges.get(i.checked_sub(1)?)?;
        (addr < end).then_some(part)
    }

    /// Add `(addr, count)` rows of one series up per part. What no part holds is `unassigned`; the rows and `unassigned` add up to `total`.
    /// `blocks` turns a count into a count per DSP block.
    pub fn sum(&self, addrs: &[(u64, u64)], blocks: Option<f64>) -> StageReport {
        let mut counts = vec![0u64; self.parts.len()];
        let mut unassigned = 0u64;
        let mut total = 0u64;
        for &(addr, count) in addrs {
            total += count;
            match self.part_of(addr) {
                Some(i) => counts[i] += count,
                None => unassigned += count,
            }
        }
        // true by construction (every count goes to one part or to `unassigned`): a check of this code, not of any input
        debug_assert_eq!(counts.iter().sum::<u64>() + unassigned, total);
        let row = |self_count: u64| StageCount {
            self_count,
            share: if total == 0 {
                0.0
            } else {
                100.0 * self_count as f64 / total as f64
            },
            per_block: blocks.map(|b| self_count as f64 / b),
            est_cycles: None,
            pct_of_block: None,
        };
        StageReport {
            rows: self
                .parts
                .iter()
                .zip(&counts)
                .map(|(p, &n)| StageRow {
                    stage: p.stage.clone(),
                    part: p.id.clone(),
                    nodes: p.nodes.clone(),
                    outside: p.outside.clone(),
                    count: row(n),
                })
                .collect(),
            unassigned: row(unassigned),
            total: row(total),
        }
    }
}

/// A count, its share of the series total (0 to 100) and, for a SHARC series with `sharc.blocks`, the count per DSP block.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StageCount {
    pub self_count: u64,
    pub share: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub per_block: Option<f64>,
    /// With a calibration: the estimated device cycles per block (the fit factor of the DSP rows).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub est_cycles: Option<f64>,
    /// With a calibration that knows the block length: the budget cycles as a percentage of a block.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pct_of_block: Option<f64>,
}

impl StageCount {
    fn calibrate(&mut self, c: &Calibration) {
        let Some(e) = self.per_block.and_then(|b| c.dsp_estimate(b)) else {
            return;
        };
        self.est_cycles = Some(e.cycles);
        self.pct_of_block = e.share_of_block.map(|x| x * 100.0);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StageRow {
    pub stage: String,
    pub part: String,
    /// The nodes of the topology whose sum this is; several are shown together, the sum is never divided.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub nodes: Vec<String>,
    /// Why the count is in no node.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outside: Option<String>,
    #[serde(flatten)]
    pub count: StageCount,
}

/// The parts of a series in table order, what no part holds, and the series total (`rows` + `unassigned` = `total`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StageReport {
    pub rows: Vec<StageRow>,
    pub unassigned: StageCount,
    pub total: StageCount,
}

impl StageReport {
    /// Add the estimated cycles per block and the share of a block to every row, with the factor of the DSP rows (`calibrate`).
    pub fn calibrate(&mut self, c: &Calibration) {
        for r in &mut self.rows {
            r.count.calibrate(c);
        }
        self.unassigned.calibrate(c);
        self.total.calibrate(c);
    }
}

/// The text view: one line per part, then `unassigned` and the total.
pub fn text(r: &StageReport) -> String {
    use std::fmt::Write;
    let mut s = String::new();
    let cell = |c: &StageCount| {
        let pb = c
            .per_block
            .map_or(String::new(), |b| format!(" {b:>12.1}/block"));
        let est = c
            .est_cycles
            .map_or(String::new(), |e| format!(" {e:>12.0} cyc/blk"));
        let pct = c
            .pct_of_block
            .map_or(String::new(), |p| format!(" {p:6.2}% of block"));
        format!("{:>14} {:5.1}%{pb}{est}{pct}", c.self_count, c.share)
    };
    for row in &r.rows {
        // what the sum covers: the nodes that share it, or why it is in none
        let covers = match &row.outside {
            Some(why) => why.clone(),
            None => row.nodes.join(", "),
        };
        let _ = writeln!(
            s,
            "  {:<8} {:<12} {}  {covers}",
            row.stage,
            row.part,
            cell(&row.count)
        );
    }
    let _ = writeln!(s, "  {:<21} {}", "unassigned", cell(&r.unassigned));
    let _ = writeln!(s, "  {:<21} {}", "total", cell(&r.total));
    s
}

#[cfg(test)]
mod tests;
