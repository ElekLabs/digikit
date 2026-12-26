//! The canvas pages: a machine's, with a draw function and binds to its own parameters.

use super::{units, words};
use crate::{Declaration, Memory, Problem, Rule, TableKind};
use dkrt_sdk::declaration as layout;

pub(super) fn check<M: Memory>(declaration: &Declaration<'_, M>) -> Result<(), Problem> {
    for i in 0..declaration.count(TableKind::Pages) {
        let page = declaration.page(i)?;
        let refused = |rule| Problem {
            table: TableKind::Pages,
            entry: i,
            rule,
        };
        if units::find(declaration, page.unit())? != Some(TableKind::Machines) {
            return Err(refused(Rule::UnknownUnit));
        }
        words::text(page.label(), layout::PAGE_LABEL_BYTES).map_err(refused)?;
        words::text(page.short_label(), layout::PAGE_LABEL_BYTES).map_err(refused)?;
        if page.flags() & !layout::PAGE_FLAGS_ALL != 0 {
            return Err(refused(Rule::BadValue("flags")));
        }
        if page.draw().is_none_or(|at| at & 1 != 0) {
            return Err(refused(Rule::BadPointer("draw")));
        }
        if page.input().is_some_and(|at| at & 1 != 0) {
            return Err(refused(Rule::BadPointer("input")));
        }
        for bind in page.binds() {
            let ok = match u32::from(bind.kind) {
                layout::BIND_NONE => bind.index == 0,
                layout::BIND_LOCAL => true,
                layout::BIND_PARAM => {
                    u32::from(bind.index) < declaration.count(TableKind::Parameters)
                        && declaration.parameter(u32::from(bind.index))?.unit() == Some(page.unit())
                }
                _ => false,
            };
            if !ok {
                return Err(refused(Rule::BadBind));
            }
        }
    }
    Ok(())
}
