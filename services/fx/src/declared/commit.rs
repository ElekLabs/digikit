//! The commit of a module's collection (`Records::commit`).
use super::*;
use dkrt_abi::core_api::{CoreApi, LOG_INFO};
use dkrt_abi::provider::Status;
use dkrt_abi::service::{commit_phase, ModuleCommitCtx};
use dkrt_abi::PROVIDER_BASE;
use dkrt_sdk::*;

impl Builder {
    /// The commit of module record `rec` (`Records::commit`): `PREPARE` checks the collection and measures its records, `WRITE` writes them; `DECLARE` (after the registry walker's
    /// check) declares the route flags and defaults of the effects' DSP rows. The collection is closed after the `DECLARE` pass.
    ///
    /// `declare` takes the declarations of one effect record: its ordinal in the module, its route flags and the defaults of its words; false when the module has no such row.
    ///
    /// # Safety
    /// `c.sink` is the loader's sink.
    pub unsafe fn commit<C: CoreApi>(
        &mut self,
        core: &C,
        rec: usize,
        c: &ModuleCommitCtx,
        declare: &mut dyn FnMut(u32, Option<u32>, Option<[u32; 8]>) -> bool,
    ) -> Result<(), Status> {
        if !self.gate.is_open_for(rec) {
            return Ok(()); // no `begin` for this record: nothing was collected
        }
        // the effects a module declares with tables join the collection before its first check
        if c.phase == commit_phase::PREPARE && rec < PROVIDER_BASE {
            self.take_tables(c)?;
        }
        let b = &self.build;
        if b.err != 0 {
            return Err(b.err);
        }
        // a provider adds no effect of its own
        if rec >= PROVIDER_BASE {
            return if b.is_empty() { Ok(()) } else { Err(E_FORMAT) };
        }
        let sink = &mut *c.sink;
        if c.phase == commit_phase::PREPARE {
            if b.is_empty() {
                return Ok(());
            }
            let r = check_commit(b, c.keys);
            if r != OK {
                return Err(r);
            }
            return lower(b, c.keys, sink);
        }
        if c.phase == commit_phase::WRITE {
            if !b.is_empty() {
                lower(b, c.keys, sink)?;
                self.glyphs = b.glyphs();
            }
            return Ok(());
        }
        // DECLARE: the walker's check found nothing wrong
        if !b.is_empty() {
            // the routes and defaults of each effect's row; without `dk_fx_set_routes` the effect runs on the master only (the rule of the old `routes` field)
            let mut f = 0;
            while f < b.nf {
                let fx = &b.fxs[f];
                let par = if fx.page >= 0 {
                    Some(fx_defaults(b, f))
                } else {
                    None
                };
                if !declare(fx.index, Some(fx_flags_of_decl(fx)), par) {
                    return Err(E_FORMAT); // no such effect in the module's DSP section
                }
                f += 1;
            }
        }
        // the rows the declarations take, for `module:check` (the events of a machine module's latch masks are the model)
        let wants = crate::declared::RowWants::of(b);
        if !wants.is_none() {
            core.log(
                logk::MODULE_FX_ROWS,
                LOG_INFO,
                [
                    core.boot_index(),
                    wants.param_rows(),
                    wants.send_rows(),
                    0,
                    0,
                ],
            );
        }
        self.end();
        Ok(())
    }
}
