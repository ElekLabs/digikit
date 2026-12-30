//! Outcomes from measurements and expectations, and one outcome for each check and knob.

use std::collections::BTreeMap;

use super::{
    expectation::Expectations,
    level::Level,
    measurement::{Measurement, State},
    outcome::{Candidate, Outcome, Status},
};

pub(crate) fn judge(
    module: &str,
    measurements: &[Measurement],
    expectations: &Expectations,
) -> Vec<Candidate> {
    measurements
        .iter()
        .enumerate()
        .map(|(source, m)| {
            let expected = expectations.of(m);
            let exception = expected.and_then(|e| e.exception(module, m.knob.as_deref()));
            let (status, over) = match (expected, m.state) {
                (None, _) => (Status::Info, 0.0),
                _ if exception.is_some() => (Status::Exempt, 0.0),
                (_, State::Stepped) => (Status::Stepped, 0.0),
                (_, State::NotMeasured) => (Status::NotJudged, 0.0),
                (_, State::Unchanged) => (Status::Pass, 0.0),
                (Some(e), State::Measured) if e.over(m.value) > 0.0 => {
                    (Status::Fail, e.over(m.value))
                }
                _ => (Status::Pass, 0.0),
            };
            Candidate {
                outcome: Outcome {
                    test: m.test,
                    check: m.check.clone(),
                    knob: m.knob.clone(),
                    expectation: expected.map(|e| e.id.clone()),
                    level: expected.map(|e| e.level),
                    status,
                    value: exception.map_or_else(|| m.text.clone(), |e| e.reason.clone()),
                    limit: expected.map(|e| e.limit.clone()),
                    over,
                    detail: m.detail.clone(),
                    plot: None,
                    provisional: expected.is_some_and(|e| e.provisional),
                    no_reference: expected.is_some_and(|e| e.unreferenced(m.knob.as_deref())),
                },
                source,
            }
        })
        .collect()
}

/// Which of two outcomes of one check says more: a failure, then a pass, then why it was not judged.
fn weight(outcome: &Outcome) -> (u8, f64) {
    let class = match outcome.status {
        Status::Fail => 5,
        Status::Pass => 4,
        Status::Exempt => 3,
        Status::Stepped => 2,
        Status::NotJudged => 1,
        Status::NotDeclared | Status::Info => 0,
    };
    (class, outcome.over)
}

/// One outcome for each (level, check, knob): the worst over devices, sounds and motions. Failures come first, the lowest
/// level and then the furthest past its bound first. Reported values stay as they are.
pub(crate) fn collapse(all: Vec<Candidate>) -> Vec<Candidate> {
    let mut kept: Vec<Candidate> = Vec::new();
    let mut at: BTreeMap<(Level, String, Option<String>), usize> = BTreeMap::new();
    for candidate in all {
        let o = &candidate.outcome;
        let Some(level) = o.level else {
            kept.push(candidate);
            continue;
        };
        match at.get(&(level, o.check.clone(), o.knob.clone())) {
            Some(&i) => {
                if weight(o) > weight(&kept[i].outcome) {
                    kept[i] = candidate;
                }
            }
            None => {
                at.insert((level, o.check.clone(), o.knob.clone()), kept.len());
                kept.push(candidate);
            }
        }
    }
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
