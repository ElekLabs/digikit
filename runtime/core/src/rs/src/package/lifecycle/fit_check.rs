//! The ledger's verdict on a module's reload or load before anything is taken down (docs/plans/extensibility.md section 7).
use super::codes::{after_restore, code_of, detail_of};
use super::rt::Rt;
use crate::package::loader::{Images, Loader, Registry};
use crate::package::refusal_detail::*;
use dkrt_abi::package::PackageId;
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_sdk::BOOT_ROWS;
use dkrt_sdk::OK;

impl<P: PackagePlatform, M: Images, R: Registry> Rt<P, M, R> {
    /// The checks of a reload of module record `rec` by the file at `path`, before anything is unloaded: the loader's (`Loader::reload_check`), then the fit: the new file's pools
    /// and claims against the ledger with the old module's returned. `OK`, or the refusal (`E_PLAN_FIT` for a shortage). Nothing is taken down or kept.
    pub unsafe fn reload_check(&mut self, rec: usize, path: *const u8) -> i32 {
        let r = self.loader().reload_check(rec, path);
        if r != OK {
            return r;
        }
        // the package is the record the module is loaded in, and the manifest reads the table of package `id` at index `id`: the table the verdict lends is at `rec`, which is the
        // module's selection index (a module is loaded in the record of its index, as `live_load` does)
        debug_assert_eq!(self.loader().sel_index(rec) as usize, rec);
        self.check_fit(PackageId(rec as u8), rec, path, true)
    }

    /// The checks of a load of the file at `path` into selection index `k` (`Loader::live_check_load`): the loader's, then the fit against the ledger as it is. The module is
    /// loaded in record `k` (`Rt::live_load`), so `k` is its package and its table's place.
    pub unsafe fn live_check_load(&mut self, k: usize, path: *const u8) -> i32 {
        let r = self.loader().live_check_load(k, path);
        if r != OK {
            return r;
        }
        self.check_fit(PackageId(k as u8), k, path, false)
    }

    /// The ledger's verdict on package `id` with the table of the file at `path`: the table is kept at index `table` while the manager reads it (the manifest reads the table of
    /// package `id` at index `id`) and put back after. A table that cannot be put back to a graph that parses is reported over the verdict (`after_restore`).
    unsafe fn check_fit(
        &mut self,
        id: PackageId,
        table: usize,
        path: *const u8,
        reloading: bool,
    ) -> i32 {
        let Some(m) = self.mgr() else {
            return OK;
        };
        let l = self.loader();
        let lent = match l.lend_table(table, path) {
            Ok(lent) => lent,
            Err(code) => {
                l.note_refusal(RefusalDetail::new(RULE_FILE, id.0, code as u32));
                return code;
            }
        };
        // the load's scratch for the services' builder calls is arena the load holds with its blocks: the verdict counts it, so a load cannot pass the fit and then fail for it
        let scratch = l.scratch_need(table);
        m.manifest_mut()
            .lend_scratch(id, &[Loader::<P, M, R>::settle_bytes(), scratch]);
        m.manifest_mut().reread(BOOT_ROWS);
        let out = if let Err(e) = m.refresh_graph() {
            Err(e)
        } else if reloading {
            m.check_reload_fit_of(id)
        } else {
            m.check_load_fit(id)
        };
        l.return_table(table, lent);
        m.manifest_mut().return_scratch();
        m.manifest_mut().reread(BOOT_ROWS);
        let verdict = match out {
            Ok(()) => OK,
            Err(e) => {
                l.note_refusal(detail_of(&e));
                code_of(&e)
            }
        };
        after_restore(verdict, m.refresh_graph())
    }
}
