//! The words of a [`Problem`] of `module_tables::check`, for a module author.

use crate::error::*;
use module_tables::{Declaration, Memory, Problem, Rule, TableKind};

pub(super) fn of<M: Memory>(declaration: &Declaration<'_, M>, problem: &Problem) -> Error {
    let table = match problem.table {
        TableKind::Machines => "dk_module_machines",
        TableKind::Effects => "dk_module_effects",
        TableKind::Parameters => "dk_module_parameters",
        TableKind::Pages => "dk_module_pages",
    };
    let id = match problem.table {
        TableKind::Machines => declaration
            .machine(problem.entry)
            .map(|m| m.identity().id()),
        TableKind::Effects => declaration.effect(problem.entry).map(|e| e.identity().id()),
        TableKind::Parameters => declaration.parameter(problem.entry).map(|p| p.id()),
        TableKind::Pages => Err(*problem),
    };
    let named = id.map_or_else(
        |_| String::new(),
        |id| format!(" ({:?})", String::from_utf8_lossy(id)),
    );
    let why = match problem.rule {
        Rule::Unreadable(field, fault) => format!(
            "the field at byte {field} does not read: {}",
            crate::image_reader::ImageReader::refusal(fault, "it").0
        ),
        Rule::BadId => "an id is 1 to 31 characters of a-z, 0-9, `-` and `_`".into(),
        Rule::DuplicateId => "the id, or its hash, is declared twice".into(),
        Rule::BadText => "a label is empty, too long for its field or not printable ASCII".into(),
        Rule::UnknownUnit => "`unit` names no machine or effect of the module (a page: no machine)".into(),
        Rule::FieldOfNoKind(field) => format!("{field} means nothing for this kind: leave it 0"),
        Rule::BadValue(field) => format!("{field} holds a value it cannot have"),
        Rule::BadRange => "the range needs min below max with the default inside, and a knob value within -128 to 127 steps".into(),
        Rule::BadPair => "`above` names an earlier parameter of the same machine that is in no other pair".into(),
        Rule::BadBind => "a bind names no parameter of the page's machine, or has an unknown kind".into(),
        Rule::BadPointer(field) => format!("{field} is missing, odd or outside the image"),
        Rule::TooManyKnobs => format!(
            "an effect has {} parameters at most",
            dkrt_sdk::declaration::EFFECT_PARAMS
        ),
    };
    err!("{table}[{}]{named}: {why}", problem.entry)
}
