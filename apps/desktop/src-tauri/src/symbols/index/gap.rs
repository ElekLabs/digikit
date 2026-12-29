//! What a database cannot say, in the words that the page shows. The views name a missing part in
//! `x_meta`; the words there are for the command line, so this reads only which parts are missing.
//! A row that a processor can never fill has no words: the page leaves it out.

use super::{Processor, release_database::ReleaseDatabase};

/// Emulator runs record DSP functions, and only the DSP's code is read for loads and for a cost.
pub(super) fn records_runs_and_loads(cpu: Processor) -> bool {
    cpu == Processor::Sharc
}

/// Why no load of a parameter is known; none when the database looked.
pub(super) fn reads(database: &ReleaseDatabase) -> Option<String> {
    database
        .is_missing("x_parameter")
        .then(|| "No parameter table in this database".into())
}

/// Why no observed response is known; none when runs are recorded.
pub(super) fn responds(database: &ReleaseDatabase) -> Option<String> {
    reads(database).or_else(|| {
        database
            .is_missing("x_responds")
            .then(|| "No emulator tests for this device".into())
    })
}

pub(super) fn cost(database: &ReleaseDatabase) -> String {
    if database.is_missing("x_function.cost") {
        "No estimate in this database".into()
    } else {
        "Unknown: loop count is not constant".into()
    }
}

/// What the list of calls leaves out.
pub(super) fn calls(database: &ReleaseDatabase) -> Option<String> {
    if database.is_missing("x_edge.unresolved") {
        Some("Some register calls are not listed".into())
    } else {
        database
            .is_missing("x_edge.indirect")
            .then(|| "Indirect and direct calls not separated".into())
    }
}

pub(super) fn pair(database: &ReleaseDatabase) -> Option<String> {
    database
        .is_missing("x_function.pair_entry")
        .then(|| "No device pairs in this database".into())
}
