//! The list of one release: its parameters, then the functions of the DSP and of the main processor.
//! A query narrows that list, and the answer is one page of it. No text and no chip is the same query
//! as any other: it narrows nothing.

mod functions;
mod matches;
mod parameters;
mod terms;
mod window;

use serde::{Deserialize, Serialize};

use super::{
    DatabaseStatus, FirmwareIndex, FunctionRef, ParameterRef, Processor,
    release_database::ReleaseDatabase, sql_error,
};
use functions::Functions;
pub(crate) use matches::Matches;
use terms::Terms;

#[cfg(test)]
mod tests;

/// The most rows of one page.
const MAX_LIMIT: usize = 200;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Query {
    #[serde(default)]
    pub(crate) text: String,
    /// Both processors when there is none.
    pub(crate) cpu: Option<Processor>,
    #[serde(default)]
    pub(crate) named_only: bool,
    /// The number of rows of the list before the page.
    #[serde(default)]
    pub(crate) offset: usize,
    pub(crate) limit: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SectionId {
    Parameters,
    Dsp,
    Main,
}

/// One part of the list, with the number of its rows on all pages together.
#[derive(Debug, Serialize)]
pub(crate) struct Section {
    pub(crate) id: SectionId,
    pub(crate) count: usize,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub(crate) enum Row {
    Parameter(ParameterRef),
    Function {
        #[serde(flatten)]
        function: FunctionRef,
        /// The string of the function that was found, when it was not the function itself.
        string: Option<String>,
    },
}

#[derive(Debug, Serialize)]
pub(crate) struct Page {
    /// Changes when a database was written or replaced: rows of another revision do not fit.
    pub(crate) revision: String,
    /// In the order of the list, also the empty ones.
    pub(crate) sections: Vec<Section>,
    pub(crate) offset: usize,
    pub(crate) rows: Vec<Row>,
    /// The parameter that the text names, when it names exactly one.
    pub(crate) via: Option<String>,
    pub(crate) databases: Vec<DatabaseStatus>,
}

impl FirmwareIndex {
    pub(crate) fn list(&self, query: &Query) -> Result<Page, String> {
        let terms = Terms::new(&query.text);
        let asked = |database: &ReleaseDatabase| {
            query.cpu.is_none_or(|cpu| cpu == database.cpu()) && database.ready().is_some()
        };
        // the main processor first: its parameter table has the device's own order
        let holders = [&self.coldfire, &self.sharc]
            .into_iter()
            .filter(|database| asked(database));
        let parameters = parameters::narrowed(holders, terms.as_ref()).map_err(sql_error)?;
        let functions = [&self.sharc, &self.coldfire].map(|database| {
            asked(database).then(|| Functions::new(database, terms.as_ref(), query.named_only))
        });
        let mut counts = [parameters.len(), 0, 0];
        for (count, of) in counts[1..].iter_mut().zip(&functions) {
            if let Some(of) = of {
                *count = of.count().map_err(sql_error)?;
            }
        }
        let limit = query.limit.clamp(1, MAX_LIMIT);
        let [first, rest @ ..] = window::parts(counts, query.offset, limit);
        let via = match (&terms, parameters.as_slice()) {
            (Some(_), [only]) => Some(only.id.clone()),
            _ => None,
        };
        let mut rows: Vec<Row> = parameters
            .into_iter()
            .skip(first.skip)
            .take(first.take)
            .map(Row::Parameter)
            .collect();
        for (part, of) in rest.into_iter().zip(&functions) {
            if let Some(of) = of.as_ref().filter(|_| part.take > 0) {
                rows.extend(of.rows(part).map_err(sql_error)?);
            }
        }
        let ids = [SectionId::Parameters, SectionId::Dsp, SectionId::Main];
        Ok(Page {
            revision: format!("{}|{}", self.sharc.revision(), self.coldfire.revision()),
            sections: ids
                .into_iter()
                .zip(counts)
                .map(|(id, count)| Section { id, count })
                .collect(),
            offset: query.offset,
            rows,
            via,
            databases: self.databases(),
        })
    }
}
