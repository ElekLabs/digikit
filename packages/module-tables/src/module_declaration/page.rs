//! One custom page of a machine: its callbacks and what each encoder holds.

use super::{put, ModuleDeclaration};
use crate::TableKind;
use crate::{Reason, Relocations};
use dkrt_abi::declared::{DeclaredBind, DeclaredPage};
use dkrt_sdk::declaration as layout;

impl<R: Relocations> ModuleDeclaration<R> {
    /// Page `i` of the table, decoded into `out`, its references resolved.
    pub fn page(&self, i: u32, out: &mut DeclaredPage) -> Result<(), Reason> {
        let declaration = self.declaration();
        let page = declaration.page(i).map_err(|_| Reason::Unreadable)?;
        out.machine = self
            .machine_named(page.unit())?
            .ok_or(Reason::BadReference)?;
        out.flags = page.flags();
        out.draw = page.draw().ok_or(Reason::BadPointer)?;
        out.input = page.input().unwrap_or(0);
        out.arg = page.arg().unwrap_or(0);
        for (to, bind) in out.binds.iter_mut().zip(page.binds()) {
            // a bound parameter is one of the page's own machine
            if u32::from(bind.kind()) == layout::BIND_PARAM {
                let index = u32::from(bind.index());
                if index >= self.count(TableKind::Parameters)
                    || self.parameter_def(index)?.unit() != Some(page.unit())
                {
                    return Err(Reason::BadReference);
                }
            }
            *to = DeclaredBind {
                kind: bind.kind(),
                index: bind.index(),
            };
        }
        put(&mut out.label, page.label())?;
        put(&mut out.short_label, page.short_label())
    }
}
