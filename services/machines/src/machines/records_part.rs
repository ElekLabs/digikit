//! The `Records` part (interface B) of the owner `Machines`, as an `impl` block of the owner in its folder: the machine, parameter, page, click-action and native-page records of
//! the `register` section. `begin` and `commit` are the collection's side (`declared::OpenCollection`), `check` the seven steps over the block the services wrote (`crate::module_records::check`), `apply`
//! one native page record of a consumer that came up (the rows came up in `Provider::attach`, `machines.rs`). A consumer that goes down is `Provider::detach`.
use super::{status, Machines};
use crate::declared::CollectionSize;
use crate::module_records::check::{
    ck_actions, ck_counts, ck_device, ck_native, ck_owners, ck_records, ck_rows, counts_of, fits,
    Ctx,
};
use crate::native_page::record;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::provider::{Consumer, Records, Status};
use dkrt_abi::service::{check_step, CheckCtx, ModuleCommitCtx, Problem};
use dkrt_sdk::*;

impl<C: CoreApi> Records<C> for Machines {
    fn validate(kind: u32, bodies: &[&[u8]], report: &mut dyn FnMut(Problem)) {
        crate::module_records::record_rules::records(kind, bodies, report)
    }

    fn scratch_bytes(&self, _core: &C, keys: &KeysCopy) -> usize {
        CollectionSize::of(keys).bytes()
    }

    fn begin(&mut self, _core: &C, module: usize, keys: &KeysCopy, scratch: &mut [u8]) {
        // SAFETY: the loader lends `scratch` for `scratch_bytes(keys)` bytes until the load's last phase returns, and every end of the load closes the collection (`OpenCollection::end`)
        // first; `size` is the one `scratch_bytes` counted
        unsafe {
            self.open_collection()
                .begin(module, &CollectionSize::of(keys), scratch)
        }
    }

    fn commit(&mut self, core: &C, module: usize, c: &ModuleCommitCtx) -> Result<(), Status> {
        // SAFETY: `c.sink` and `c.keys` are the loader's
        status(unsafe { self.commit_collection(core, module, c) })
    }

    fn check(&mut self, core: &C, step: u32, c: &CheckCtx) -> Result<(), Status> {
        use check_step as st;
        // SAFETY: `c.reg` is the section the registry walker checked; `inf` is the registry's table
        unsafe {
            let inf = dkrt_svc_rows::rows_info(core);
            if inf.is_null() || !fits(inf) {
                // the machine, parameter, page, action and native page records need this registry: a section without them does not
                let none = counts_of(c.reg) == (0, 0, 0, 0, 0);
                return if step == st::COUNTS && !none {
                    Err(E_NO_REGISTRY)
                } else {
                    Ok(())
                };
            }
            let c = &Ctx {
                reg: c.reg,
                image_size: c.image_size,
                inf,
                state: self.reg(),
                numbers: self.numbers(),
            };
            status(if step == st::COUNTS {
                ck_counts(c)
            } else if step == st::ACTIONS {
                ck_actions(c)
            } else if step == st::NATIVE {
                ck_native(core, c)
            } else if step == st::DEVICE {
                ck_device(c)
            } else if step == st::RECORDS {
                ck_records(core, c)
            } else if step == st::OWNERS {
                ck_owners(core, c)
            } else if step == st::ROWS {
                ck_rows(core, c)
            } else {
                OK
            })
        }
    }

    /// A native page record, in file order after every machine row is in: its callbacks are registered. Other kinds: nothing to do.
    fn apply(
        &mut self,
        core: &C,
        kind: u32,
        body: &[u8],
        consumer: &Consumer<'_>,
    ) -> Result<(), Status> {
        if !record::is_kind(kind) {
            return Ok(());
        }
        let whole = if kind == record::KIND_V2 {
            record::LEN_V2
        } else {
            record::LEN
        };
        if body.len() < whole as usize - 8 {
            return Err(E_FORMAT);
        }
        // SAFETY: `body` holds the record's body; the registry and the page functions are the image's, through the core
        status(unsafe { self.apply_native_page(core, kind, body.as_ptr(), consumer) })
    }
}
