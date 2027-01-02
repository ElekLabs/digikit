//! The words of a [`Problem`] of `module_tables::check`, for a module author.

use crate::error::*;
use module_tables::{Declaration, Memory, Problem, Rule, TableKind};

/// Two knobs that the device cannot tell apart: the later one is `entry`.
fn taken<M: Memory>(declaration: &Declaration<'_, M>, entry: u32, earlier: u32) -> String {
    let words = |i| {
        let p = declaration.parameter(i).ok()?;
        let text = |bytes| String::from_utf8_lossy(bytes).into_owned();
        Some((text(p.id()), p.unit().map_or("a setting".into(), text)))
    };
    let (Some((first, one)), Some((second, other))) = (words(earlier), words(entry)) else {
        return "an id is declared twice".into();
    };
    if first != second {
        return format!("{first:?} of {one} and {second:?} of {other} have one hash: rename one");
    }
    let by = if one == other {
        format!("twice by {one}")
    } else {
        format!("by {one} and by {other}")
    };
    format!("{first:?} is used {by}: give each knob its own id; the label may stay the same")
}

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
    // the words of a taken id name it themselves
    let id = id
        .ok()
        .filter(|_| !matches!(problem.rule, Rule::ParameterIdTaken(_)));
    let named = id.map_or_else(String::new, |id| {
        format!(" ({:?})", String::from_utf8_lossy(id))
    });
    let why = match problem.rule {
        Rule::Unreadable(field, fault) => format!(
            "the field at byte {field} does not read: {}",
            crate::image_reader::ImageReader::refusal(fault, "it").0
        ),
        Rule::BadId => "an id is 1 to 31 characters of a-z, 0-9, `-` and `_`".into(),
        Rule::DuplicateId => "the id, or its hash, is declared twice".into(),
        Rule::ParameterIdTaken(earlier) => taken(declaration, problem.entry, earlier),
        Rule::BadText => "a label is empty, too long for its field or not printable ASCII".into(),
        Rule::UnknownUnit => "`unit` names no machine or effect of the module (a page: no machine)".into(),
        Rule::FieldOfNoKind(field) => format!("{field} means nothing for this kind: leave it 0"),
        Rule::BadValue(field) => format!("{field} holds a value it cannot have"),
        Rule::BadRange => "the range needs min not above max with the default inside, and the values that the knob (`feel`) holds; an effect needs min below max".into(),
        Rule::Reserved => "a reserved byte is not 0".into(),
        Rule::NoBinds => "a canvas page binds at least one encoder".into(),
        Rule::PageTaken => "another page of the machine has this place: a machine has a first and a second canvas page, and one entry with the texts of its knob page".into(),
        Rule::NoKnobPage => "a page with no draw and no input names the knob page, and the machine has no parameter".into(),
        Rule::TooManyPages => format!(
            "a module has {} pages at most, counting the knob page of each machine",
            dkrt_sdk::limits::MACHINE_PAGES
        ),
        Rule::BadPair => "`above` names an earlier parameter of the same machine that is in no other pair".into(),
        Rule::BadBind => "a bind names no parameter of the page's machine, or has an unknown kind".into(),
        Rule::BadPointer(field) => format!("{field} is missing, odd or outside the image"),
        Rule::TooManyKnobs => format!(
            "a machine has {} parameters at most and an effect {}",
            dkrt_sdk::limits::PAGE_KNOBS,
            dkrt_sdk::declaration::EFFECT_PARAMS
        ),
    };
    err!("{table}[{}]{named}: {why}", problem.entry)
}
