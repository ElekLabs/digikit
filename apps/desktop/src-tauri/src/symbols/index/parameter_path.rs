//! How a parameter reaches the sound, as far as facts go: the function that loads it, the functions seen to
//! work state out from it in order of time, and the sound when one was seen to change the signal.

use std::collections::BTreeSet;

use serde::Serialize;

use super::{FunctionRef, ParameterRef, response::Responder};

/// The most functions that derive state a path draws; the rest is counted.
const DERIVERS: usize = 4;

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Role {
    Reads,
    Derives,
    Signal,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Step {
    #[serde(flatten)]
    pub(crate) function: FunctionRef,
    pub(crate) role: Role,
    pub(crate) first_ms: Option<f64>,
}

#[derive(Debug, Serialize)]
pub(crate) struct ParameterPath {
    pub(crate) parameter: ParameterRef,
    pub(crate) steps: Vec<Step>,
    /// Functions that derive state from it and are not drawn.
    pub(crate) more: usize,
    /// A function was seen to change the signal with it.
    pub(crate) sound: bool,
    /// The number of cases that the observed parts rest on; 0 when nothing here was observed.
    pub(crate) tests: usize,
}

/// What the database knows about one parameter: who loads it, and who was seen to respond to it, each
/// list in the order a path takes them.
pub(super) struct Facts {
    pub(super) readers: Vec<FunctionRef>,
    pub(super) derivers: Vec<Responder>,
    pub(super) signal: Vec<Responder>,
}

impl ParameterPath {
    /// The path of `parameter` as the page of the function at `entry` draws it.
    pub(super) fn through(entry: i64, parameter: ParameterRef, facts: Facts) -> Self {
        let Facts {
            mut readers,
            derivers,
            signal,
        } = facts;
        let mut steps = Vec::new();
        let mut cases = BTreeSet::new();

        // the function itself where it loads the word, else the first that does
        let own = readers.iter().position(|found| found.entry == entry);
        let reader = (!readers.is_empty()).then(|| readers.swap_remove(own.unwrap_or(0)));
        let loader = reader.as_ref().map(|found| found.entry);
        steps.extend(reader.map(|function| Step {
            function,
            role: Role::Reads,
            first_ms: None,
        }));

        let mut more = 0;
        let derivers = derivers
            .into_iter()
            .filter(|found| Some(found.function.entry) != loader);
        for (index, found) in derivers.enumerate() {
            // the function of the page is drawn wherever it stands
            if index < DERIVERS || found.function.entry == entry {
                cases.extend(found.cases.iter().cloned());
                steps.push(Step::observed(found, Role::Derives));
            } else {
                more += 1;
            }
        }

        let sound = !signal.is_empty();
        cases.extend(signal.iter().flat_map(|found| found.cases.iter().cloned()));
        if steps.iter().all(|drawn| drawn.function.entry != entry)
            && let Some(own) = signal
                .into_iter()
                .find(|found| found.function.entry == entry)
        {
            steps.push(Step::observed(own, Role::Signal));
        }

        Self {
            parameter,
            steps,
            more,
            sound,
            tests: cases.len(),
        }
    }
}

impl Step {
    fn observed(found: Responder, role: Role) -> Self {
        Self {
            function: found.function,
            role,
            first_ms: found.first_ms,
        }
    }
}

#[cfg(test)]
mod tests;
