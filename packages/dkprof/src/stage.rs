//! The stage profile: the self counts of a SHARC series added up per part of a stage of the signal path (docs/design/stage-profile.md).
//!
//! The parts come from `[[chain.stage.part]]` of the device's chain file (`dkchain`): each lists anchors (names of `ports/fw/dsp/stage.toml`).
//! An anchor of that file covers a whole function, so a count at any address inside it belongs to its part. This is the one place that adds
//! counts up per stage: the CLI and the workbench get the rows from `dkprof.wasm`.

use crate::calibrate::Calibration;
use dkchain::{Part, check_parts};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One part as the caller read it from the chain file.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PartRow {
    pub stage: String,
    pub id: String,
    pub fns: Vec<String>,
}

/// A resolved anchor of the image: the entry `pm` (SHARC short-word pc) and the length of the function in bytes.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Anchor {
    pub name: String,
    pub pm: u64,
    pub len: u64,
}

/// The input of one table: the parts of the device and the anchors its image resolves.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct StageInput {
    pub parts: Vec<PartRow>,
    pub anchors: Vec<Anchor>,
}

/// The address ranges of every part of a device, ready to take counts.
#[derive(Clone, Debug, PartialEq)]
pub struct StageTable {
    parts: Vec<(String, String)>,
    /// `(start, end, part)` sorted by start, ends exclusive; no two overlap.
    ranges: Vec<(u64, u64, usize)>,
}

impl StageTable {
    /// Check the parts with the rule of the chain file and resolve each function name to its range. An anchor name the image does not
    /// resolve, or two ranges that overlap, is refused: a part must not name what the profile cannot place.
    pub fn new(input: &StageInput) -> Result<StageTable, String> {
        let parts: Vec<Part<'_, String>> = input
            .parts
            .iter()
            .map(|p| Part::new(&p.stage, &p.id, &p.fns))
            .collect();
        check_parts(&parts).map_err(|e| format!("stage parts: {e:?}"))?;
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
                ranges.push((a.pm, a.pm + a.len / 2, i));
            }
        }
        ranges.sort();
        if let Some(w) = ranges.windows(2).find(|w| w[1].0 < w[0].1) {
            let name = |pm: u64| {
                input
                    .anchors
                    .iter()
                    .find(|a| a.pm == pm)
                    .map_or("?", |a| a.name.as_str())
            };
            return Err(format!(
                "stage parts: {} and {} overlap",
                name(w[0].0),
                name(w[1].0)
            ));
        }
        Ok(StageTable {
            parts: parts
                .iter()
                .map(|p| (p.stage().to_string(), p.id().to_string()))
                .collect(),
            ranges,
        })
    }

    fn part_of(&self, addr: u64) -> Option<usize> {
        let i = self.ranges.partition_point(|r| r.0 <= addr);
        let (_, end, part) = *self.ranges.get(i.checked_sub(1)?)?;
        (addr < end).then_some(part)
    }

    /// Add `(addr, count)` rows of one series up per part. What no part holds is `unassigned`. The rows and `unassigned` add up to `total`,
    /// which is checked here. `blocks` turns a count into a count per DSP block.
    pub fn sum(&self, addrs: &[(u64, u64)], blocks: Option<f64>) -> Result<StageReport, String> {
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
        if counts.iter().sum::<u64>() + unassigned != total {
            return Err("stage report: the parts and unassigned do not add up to the total".into());
        }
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
        Ok(StageReport {
            rows: self
                .parts
                .iter()
                .zip(&counts)
                .map(|((stage, part), &n)| StageRow {
                    stage: stage.clone(),
                    part: part.clone(),
                    count: row(n),
                })
                .collect(),
            unassigned: row(unassigned),
            total: row(total),
        })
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
        let _ = writeln!(s, "  {:<8} {:<8} {}", row.stage, row.part, cell(&row.count));
    }
    let _ = writeln!(s, "  {:<17} {}", "unassigned", cell(&r.unassigned));
    let _ = writeln!(s, "  {:<17} {}", "total", cell(&r.total));
    s
}

#[cfg(test)]
mod tests;
