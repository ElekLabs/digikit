//! The machines and the effects: identity, and the routes and mix of an effect.

use super::words;
use crate::{Declaration, Identity, Memory, Problem, Rule, TableKind};
use dkrt_sdk::declaration as layout;

/// The identity of the unit with `id`: the machines first, then the effects.
pub(super) fn find<'m, M: Memory>(
    declaration: &Declaration<'m, M>,
    id: &[u8],
) -> Result<Option<TableKind>, Problem> {
    for i in 0..declaration.count(TableKind::Machines) {
        if declaration.machine(i)?.identity().id() == id {
            return Ok(Some(TableKind::Machines));
        }
    }
    for i in 0..declaration.count(TableKind::Effects) {
        if declaration.effect(i)?.identity().id() == id {
            return Ok(Some(TableKind::Effects));
        }
    }
    Ok(None)
}

/// Unit `n` of the module, the machines counted first: a `unit` names one of either table.
fn identity<'m, M: Memory>(
    declaration: &Declaration<'m, M>,
    n: u32,
) -> Result<(TableKind, u32, Identity<'m>), Problem> {
    let machines = declaration.count(TableKind::Machines);
    Ok(if n < machines {
        let machine = declaration.machine(n)?;
        (TableKind::Machines, n, *machine.identity())
    } else {
        let effect = declaration.effect(n - machines)?;
        (TableKind::Effects, n - machines, *effect.identity())
    })
}

pub(super) fn check<M: Memory>(declaration: &Declaration<'_, M>) -> Result<(), Problem> {
    let all = declaration.count(TableKind::Machines) + declaration.count(TableKind::Effects);
    for n in 0..all {
        let (table, entry, unit) = identity(declaration, n)?;
        let refused = |rule| Problem { table, entry, rule };
        words::id(unit.id()).map_err(refused)?;
        for earlier in 0..n {
            if words::same(identity(declaration, earlier)?.2.id(), unit.id()) {
                return Err(refused(Rule::DuplicateId));
            }
        }
        let (label, short) = match table {
            TableKind::Effects => (layout::EFFECT_LABEL_BYTES, layout::EFFECT_SHORT_BYTES),
            _ => (layout::MACHINE_LABEL_BYTES, layout::MACHINE_SHORT_BYTES),
        };
        words::text(unit.label(), label).map_err(refused)?;
        words::text(unit.short_label(), short).map_err(refused)?;
    }
    for i in 0..declaration.count(TableKind::Effects) {
        let effect = declaration.effect(i)?;
        let refused = |rule| Problem {
            table: TableKind::Effects,
            entry: i,
            rule,
        };
        let both = layout::ROUTE_MASTER | layout::ROUTE_SEND;
        if effect.routes() & !both != 0 {
            return Err(refused(Rule::BadValue("routes")));
        }
        // no routes declared: the master only
        let allowed = match effect.routes() {
            0 => layout::ROUTE_MASTER,
            routes => routes,
        };
        let def = effect.route_def();
        // 0 is the master, so it stands for no route of an effect that cannot run there
        let chosen = match def {
            0 => layout::ROUTE_MASTER,
            def => def,
        };
        if chosen & allowed != chosen || !chosen.is_power_of_two() {
            return Err(refused(Rule::BadValue("route_def")));
        }
        if effect.flags() & !layout::EFFECT_FLAG_MIX_SET != 0 {
            return Err(refused(Rule::BadValue("flags")));
        }
        let limit = if effect.flags() == 0 { 0 } else { 127 };
        if effect.mix_def() > limit {
            return Err(refused(Rule::BadValue("mix_def")));
        }
    }
    Ok(())
}
