//! The parameters: ids, one of each in the module, the fields each kind has (a knob of a machine, a knob of an effect, a setting), ranges, pointers and the pairs.

use super::{units, words};
use crate::{Declaration, Memory, ParameterDef, Problem, Rule, TableKind};
use dkrt_sdk::declaration as layout;
use dkrt_sdk::{limits, row_range};

/// What a parameter belongs to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Machine,
    Effect,
    Setting,
}

pub(super) fn check<M: Memory>(declaration: &Declaration<'_, M>) -> Result<(), Problem> {
    for i in 0..declaration.count(TableKind::Parameters) {
        let p = declaration.parameter(i)?;
        let refused = |rule| Problem {
            table: TableKind::Parameters,
            entry: i,
            rule,
        };
        let kind = match p.unit() {
            None => Kind::Setting,
            Some(unit) => match units::find(declaration, unit)? {
                Some(TableKind::Machines) => Kind::Machine,
                Some(_) => Kind::Effect,
                None => return Err(refused(Rule::UnknownUnit)),
            },
        };
        words::id(p.id()).map_err(refused)?;
        let mut knobs = 1;
        // a knob is named by its module and its id alone, so the id is one of the whole table; a setting is named the same way
        for earlier in 0..i {
            let other = declaration.parameter(earlier)?;
            if words::same(other.id(), p.id()) {
                return Err(refused(Rule::ParameterIdTaken(earlier)));
            }
            knobs += u32::from(other.unit() == p.unit());
        }
        let most = match kind {
            Kind::Machine => limits::PAGE_KNOBS as u32,
            Kind::Effect => layout::EFFECT_PARAMS,
            Kind::Setting => u32::MAX,
        };
        if knobs > most {
            return Err(refused(Rule::TooManyKnobs));
        }
        let (label, short) = match kind {
            Kind::Effect => (
                layout::EFFECT_PARAM_LABEL_BYTES,
                layout::EFFECT_PARAM_SHORT_BYTES,
            ),
            _ => (
                layout::MACHINE_PARAM_LABEL_BYTES,
                layout::MACHINE_PARAM_SHORT_BYTES,
            ),
        };
        words::text(p.label(), label).map_err(refused)?;
        words::text(p.short_label(), short).map_err(refused)?;
        if let Some(at) = p.glyph() {
            if at & 1 != 0 || !declaration.memory().contains(at, 1) {
                return Err(refused(Rule::BadPointer("glyph")));
            }
        }
        if p.on_click().is_some_and(|at| at & 1 != 0) {
            return Err(refused(Rule::BadPointer("on_click")));
        }
        fields(&p, kind).map_err(refused)?;
        range(&p, kind).map_err(refused)?;
        pair(declaration, i, &p)?;
    }
    Ok(())
}

/// No field that means nothing for the kind, and each that does holds a value it knows.
fn fields<M: Memory>(p: &ParameterDef<M>, kind: Kind) -> Result<(), Rule> {
    let unused = |set: bool, name| match set {
        true => Err(Rule::FieldOfNoKind(name)),
        false => Ok(()),
    };
    if p.reserved() != 0 {
        return Err(Rule::Reserved);
    }
    if kind != Kind::Effect {
        unused(p.display() != 0, "display")?;
        unused(p.dsp() != [0; 3], "dsp_min, dsp_max, dsp_def")?;
    }
    if kind != Kind::Machine {
        unused(p.role() != 0, "role")?;
        unused(p.min_gap() != 0, "min_gap")?;
        unused(p.above().is_some(), "above")?;
        unused(p.on_click().is_some(), "on_click")?;
        unused(
            u32::from(p.flags()) & layout::PARAMETER_FLAG_LATCHED != 0,
            "DK_PARAM_LATCHED",
        )?;
    }
    if kind != Kind::Setting {
        unused(p.scope() != 0, "scope")?;
    }
    // of a setting `arg` is the word that holds its value
    if kind == Kind::Effect {
        unused(p.arg().is_some(), "arg")?;
    } else if kind == Kind::Setting && p.arg().is_some_and(|at| at & 3 != 0) {
        return Err(Rule::BadPointer("arg"));
    }
    if kind == Kind::Effect {
        unused(
            p.min() != 0 || p.max() != 0 || p.def() != 0,
            "min, max, def",
        )?;
        unused(p.feel() != 0, "feel")?;
    }
    let known = |ok: bool, name| ok.then_some(()).ok_or(Rule::BadValue(name));
    let flags = layout::PARAMETER_FLAG_LATCHED | layout::PARAMETER_FLAG_NO_LFO;
    known(u32::from(p.flags()) & !flags == 0, "flags")?;
    match kind {
        Kind::Machine => {
            known(u32::from(p.feel()) <= layout::ROW_SLOT, "feel")?;
            known(u32::from(p.role()) <= layout::ROLE_TUNE, "role")
        }
        Kind::Effect => known(
            [layout::PERCENT, layout::BIPOLAR].contains(&u32::from(p.display())),
            "display",
        ),
        Kind::Setting => {
            let scope = u32::from(p.scope());
            known(
                scope == layout::SCOPE_TRACK || scope == layout::SCOPE_KIT,
                "scope",
            )
        }
    }
}

fn range<M: Memory>(p: &ParameterDef<M>, kind: Kind) -> Result<(), Rule> {
    let ordered = p.min() <= p.max() && p.def() >= p.min() && p.def() <= p.max();
    let ok = match kind {
        Kind::Effect => {
            let [min, max, def] = p.dsp().map(f32::from_bits);
            min < max && (max - min).is_finite() && def >= min && def <= max
        }
        // a knob holds the values of its row template, in raw units of 1/256
        Kind::Machine => row_range(u32::from(p.feel()))
            .is_some_and(|(low, high)| ordered && p.min() >= low * 256 && p.max() <= high * 256),
        Kind::Setting => ordered,
    };
    ok.then_some(()).ok_or(Rule::BadRange)
}

/// `above` names an earlier knob of the same machine that is in no pair yet, with a gap of 1 to 255.
fn pair<M: Memory>(
    declaration: &Declaration<'_, M>,
    i: u32,
    p: &ParameterDef<M>,
) -> Result<(), Problem> {
    let refused = |rule| Problem {
        table: TableKind::Parameters,
        entry: i,
        rule,
    };
    let Some(lower) = p.above() else {
        return match p.min_gap() {
            0 => Ok(()),
            _ => Err(refused(Rule::FieldOfNoKind("min_gap"))),
        };
    };
    if !(1..=255).contains(&p.min_gap()) {
        return Err(refused(Rule::BadValue("min_gap")));
    }
    let mut found = false;
    for earlier in 0..i {
        let other = declaration.parameter(earlier)?;
        if other.unit() != p.unit() {
            continue;
        }
        // the lower one has no pair of its own, and no other parameter stays above it
        if other.id() == lower {
            found = other.above().is_none();
        } else if other.above() == Some(lower) || (other.above().is_some() && other.id() == p.id())
        {
            return Err(refused(Rule::BadPair));
        }
    }
    found.then_some(()).ok_or(refused(Rule::BadPair))
}
