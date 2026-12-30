//! Outcomes from measurements and expectations.

use super::{
    expectation::Expectations,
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
            let expected = expectations
                .of(m)
                .filter(|_| m.state != State::NotApplicable);
            let exception = expected.and_then(|e| e.exception(module, m.knob.as_deref()));
            let (status, over) = match (expected, m.state) {
                (None, _) | (_, State::NotApplicable) => (Status::Info, 0.0),
                _ if exception.is_some() => (Status::Exempt, 0.0),
                (_, State::Stepped) => (Status::Stepped, 0.0),
                (_, State::Pitch) => (Status::Pitch, 0.0),
                (_, State::NotMeasured) => (Status::NotJudged, 0.0),
                (_, State::Unchanged) => (Status::Pass, 0.0),
                (Some(e), _) if e.too_small(m.share) => (Status::Pass, 0.0),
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
                device: m.device.clone(),
            }
        })
        .collect()
}
