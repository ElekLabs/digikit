//! [`Builder::take_tables`]: the effects a module declares with tables, into the same collection its builder calls fill, so the commit has one input. A module declares its effects one
//! way: a table and a builder call for them together are refused (`E_DECL_TWICE`).
use super::*;
use dkrt_abi::provider::Status;
use dkrt_abi::service::ModuleCommitCtx;
use dkrt_sdk::*;
use module_tables::{check, TableKind};

impl Builder {
    /// Read the module's effect tables, judge the whole declaration and fill the collection from it. A module with no effect table leaves the collection as its calls made it, and
    /// its other tables are not read here.
    pub(super) fn take_tables(&mut self, c: &ModuleCommitCtx) -> Result<(), Status> {
        let Some(module) = c.declared() else {
            return Ok(());
        };
        let effects = module
            .declared_table(TableKind::Effects)
            .map_err(|_| E_FORMAT)?;
        if effects.count() == 0 {
            return Ok(());
        }
        if !self.build.is_empty() || self.build.err != 0 {
            return Err(E_DECL_TWICE);
        }
        let declaration = module.declaration().map_err(|_| E_FORMAT)?;
        check(&declaration).map_err(|_| E_FORMAT)?;
        self.build.declare(&declaration)
    }
}
