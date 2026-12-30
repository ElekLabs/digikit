//! One outcome for each level, check and knob, from those of every device, sound and motion.

use std::collections::BTreeMap;

use super::{
    level::Level,
    outcome::{Candidate, Status},
};

/// A check fails with one failure. It passes when every device that it applies to could judge it with at least one sound;
/// else it is not judged. A stepped, pitch or exempt value does not apply.
fn one(group: Vec<Candidate>) -> Option<Candidate> {
    let with = |status| group.iter().position(|c| c.outcome.status == status);
    let worst = |status| {
        (0..group.len())
            .filter(|&i| group[i].outcome.status == status)
            .max_by(|&a, &b| group[a].outcome.over.total_cmp(&group[b].outcome.over))
    };
    let unjudged = || {
        group.iter().position(|c| {
            c.outcome.status == Status::NotJudged
                && !group
                    .iter()
                    .any(|o| o.device == c.device && o.outcome.status == Status::Pass)
        })
    };
    let chosen = worst(Status::Fail)
        .or_else(unjudged)
        .or_else(|| with(Status::Pass))
        .or_else(|| with(Status::Exempt))
        .or_else(|| with(Status::Stepped))
        .or_else(|| with(Status::Pitch))?;
    group.into_iter().nth(chosen)
}

/// Failures come first, the lowest level and then the furthest past its bound first. Reported values stay as they are.
pub(crate) fn collapse(all: Vec<Candidate>) -> Vec<Candidate> {
    let mut groups: Vec<Vec<Candidate>> = Vec::new();
    let mut at: BTreeMap<(Level, String, Option<String>), usize> = BTreeMap::new();
    for candidate in all {
        let o = &candidate.outcome;
        let Some(level) = o.level else {
            groups.push(vec![candidate]);
            continue;
        };
        let index = *at
            .entry((level, o.check.clone(), o.knob.clone()))
            .or_insert(groups.len());
        match groups.get_mut(index) {
            Some(group) => group.push(candidate),
            None => groups.push(vec![candidate]),
        }
    }
    let mut kept: Vec<Candidate> = groups
        .into_iter()
        .filter_map(|mut group| {
            if group[0].outcome.level.is_some() {
                one(group)
            } else {
                group.pop()
            }
        })
        .collect();
    kept.sort_by(|a, b| {
        let order = |c: &Candidate| (c.outcome.status != Status::Fail, c.outcome.level);
        order(a).cmp(&order(b)).then_with(|| {
            if a.outcome.status == Status::Fail {
                b.outcome.over.total_cmp(&a.outcome.over)
            } else {
                std::cmp::Ordering::Equal
            }
        })
    });
    kept
}
