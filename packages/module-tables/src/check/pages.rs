//! The pages of a machine: the canvas pages, with a draw and an input function, binds to its own parameters and a place of its own, and the texts of its knob page.

use super::{units, words};
use crate::page_kind::{page_kind, PageFault, PageKind};
use crate::{Declaration, Memory, PageDef, Problem, Rule, TableKind};
use dkrt_sdk::declaration as layout;
use dkrt_sdk::{canvas_page_slot, limits};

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
        let parameter_unit = |k| declaration.parameter(k).map(|p| p.unit());
        let kind = page_kind(
            i,
            declaration.count(TableKind::Parameters),
            |k| declaration.page(k),
            parameter_unit,
        )?
        .map_err(|fault| {
            refused(match fault {
                PageFault::OneCallback(name) => Rule::BadPointer(name),
                PageFault::FieldOfKnobPage(name) => Rule::FieldOfNoKind(name),
                PageFault::Taken => Rule::PageTaken,
                PageFault::NoKnobPage => Rule::NoKnobPage,
            })
        })?;
        if kind == PageKind::KnobPage {
            continue;
        }
        // an overlay is the first page and a wide canvas the second
        let both = layout::PAGE_FLAG_STOCK_OVERLAY | layout::PAGE_FLAG_WIDE_CANVAS;
        if page.flags() & !layout::PAGE_FLAGS_ALL != 0 || page.flags() & both == both {
            return Err(refused(Rule::BadValue("flags")));
        }
        if page.draw().is_some_and(|at| at & 1 != 0) {
            return Err(refused(Rule::BadPointer("draw")));
        }
        if page.input().is_some_and(|at| at & 1 != 0) {
            return Err(refused(Rule::BadPointer("input")));
        }
        for bind in page.binds() {
            if bind.reserved != [0; 2] {
                return Err(refused(Rule::Reserved));
            }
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
        if page
            .binds()
            .iter()
            .all(|bind| u32::from(bind.kind) == layout::BIND_NONE)
        {
            return Err(refused(Rule::NoBinds));
        }
    }
    places(declaration)?;
    count(declaration)
}

/// After the check of each entry, a page with a `draw` is a canvas page.
fn is_canvas<M: Memory>(page: &PageDef<M>) -> bool {
    page.draw().is_some()
}

/// Each canvas page of a machine has a place of its own, the first or the second.
fn places<M: Memory>(declaration: &Declaration<'_, M>) -> Result<(), Problem> {
    let pages = declaration.count(TableKind::Pages);
    for i in 0..pages {
        if !is_canvas(&declaration.page(i)?) {
            continue;
        }
        let unit = declaration.page(i)?.unit();
        let mut of_unit = 0;
        for other in 0..pages {
            let page = declaration.page(other)?;
            of_unit += u32::from(is_canvas(&page) && page.unit() == unit);
        }
        let mut taken = 0;
        for earlier in 0..=i {
            let page = declaration.page(earlier)?;
            if !is_canvas(&page) || page.unit() != unit {
                continue;
            }
            let slot = canvas_page_slot(page.flags(), of_unit == 1 && page.flags() == 0, taken);
            if taken & (1 << slot) != 0 {
                return Err(Problem {
                    table: TableKind::Pages,
                    entry: earlier,
                    rule: Rule::PageTaken,
                });
            }
            taken |= 1 << slot;
        }
    }
    Ok(())
}

/// The canvas pages and the knob page of each machine with knobs are within the pages of one module.
fn count<M: Memory>(declaration: &Declaration<'_, M>) -> Result<(), Problem> {
    let mut pages = 0;
    for i in 0..declaration.count(TableKind::Pages) {
        pages += u32::from(is_canvas(&declaration.page(i)?));
    }
    for n in 0..declaration.count(TableKind::Machines) {
        let id = declaration.machine(n)?.identity().id();
        for i in 0..declaration.count(TableKind::Parameters) {
            if declaration.parameter(i)?.unit() == Some(id) {
                pages += 1;
                break;
            }
        }
    }
    if pages > limits::MACHINE_PAGES as u32 {
        return Err(Problem {
            table: TableKind::Pages,
            entry: 0,
            rule: Rule::TooManyPages,
        });
    }
    Ok(())
}
