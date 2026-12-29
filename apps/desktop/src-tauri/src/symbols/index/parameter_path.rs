//! How a parameter reaches the sound, as far as facts go: the function that loads it, the functions seen to
//! work state out from it in order of time, and the sound when one was seen to change the signal.

use std::collections::BTreeSet;

use rusqlite::Connection;
use serde::Serialize;

use super::{
    FunctionRef, ParameterRef,
    parameter::readers,
    release_database::ReleaseDatabase,
    response::{How, Responder, responders},
};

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

impl Facts {
    pub(super) fn of(
        database: &ReleaseDatabase,
        db: &Connection,
        id: &str,
    ) -> rusqlite::Result<Self> {
        Ok(Self {
            readers: readers(db, id)?
                .into_iter()
                .map(|entry| database.function_ref(entry))
                .collect::<rusqlite::Result<_>>()?,
            derivers: responders(database, db, id, How::Derives)?,
            signal: responders(database, db, id, How::Signal)?,
        })
    }
}

impl ParameterPath {
    /// The parameter whose path a function page draws: the one the person came `via`, else the only one of
    /// `related`, the parameters the function loads or responds to. No other one is picked for them.
    pub(super) fn choose<'a>(
        via: Option<&str>,
        related: impl IntoIterator<Item = &'a ParameterRef>,
    ) -> Option<&'a ParameterRef> {
        let mut only = None;
        let mut several = false;
        for parameter in related {
            if via == Some(parameter.id.as_str()) {
                return Some(parameter);
            }
            several |= only.is_some_and(|known: &ParameterRef| known.id != parameter.id);
            only = Some(parameter);
        }
        only.filter(|_| !several)
    }

    /// The path of `parameter`; none when there is nothing to draw. The function at `focus`, the one of the
    /// page, is drawn wherever it stands.
    pub(super) fn through(
        focus: Option<i64>,
        parameter: ParameterRef,
        facts: Facts,
    ) -> Option<Self> {
        let Facts {
            mut readers,
            derivers,
            signal,
        } = facts;
        let mut steps = Vec::new();
        let mut cases = BTreeSet::new();

        // the function itself where it loads the word, else the first that does
        let own = readers.iter().position(|found| Some(found.entry) == focus);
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
            if index < DERIVERS || Some(found.function.entry) == focus {
                cases.extend(found.cases.iter().cloned());
                steps.push(Step::observed(found, Role::Derives));
            } else {
                more += 1;
            }
        }

        let sound = !signal.is_empty();
        cases.extend(signal.iter().flat_map(|found| found.cases.iter().cloned()));
        if steps
            .iter()
            .all(|drawn| Some(drawn.function.entry) != focus)
            && let Some(own) = signal
                .into_iter()
                .find(|found| Some(found.function.entry) == focus)
        {
            steps.push(Step::observed(own, Role::Signal));
        }

        (!steps.is_empty() || sound).then_some(Self {
            parameter,
            steps,
            more,
            sound,
            tests: cases.len(),
        })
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
