//! The live job on the host (`reload::Ops`): the job's steps over the loader and the lifecycle the test built and the capacity of its platform. Where the real system's step reads
//! only the runtime's own tables, the real one is called; the DSP is not modelled (`without_dsp` modules), and no card transfer is in flight.
use crate::package::reload::Change;

use super::{Images, Loader, Registry};
use crate::boot::account_load;
use crate::fake_platform::FakePlatform;
use crate::package::lifecycle::Rt;
use crate::package::reload::{refusal_for, Ops, RealOps};
use dkrt_sdk::*;

pub(super) struct HostOps<'a, M: Images, R: Registry> {
    pub(super) l: &'a mut Loader<FakePlatform, M, R>,
    pub(super) rt: &'a mut Rt<FakePlatform, M, R>,
}

impl<M: Images, R: Registry> Ops for HostOps<'_, M, R> {
    unsafe fn find(&mut self, path: *const u8) -> Option<(usize, usize)> {
        self.l
            .rec_of_path(path)
            .or_else(|| crate::package::loader::provider_of_path(path).map(|rec| (rec, usize::MAX)))
    }
    unsafe fn is_service(&mut self, path: *const u8) -> bool {
        RealOps.is_service(path)
    }
    unsafe fn alloc_index(&mut self, path: *const u8) -> Result<usize, i32> {
        crate::boot::live_index(path, &self.l.live_at(BOOT_ROWS))
    }
    unsafe fn refusal(&mut self, rec: Option<usize>) -> Option<i32> {
        let rt = &mut *self.rt;
        match rec {
            Some(r) if r >= dkrt_abi::PROVIDER_BASE => {
                refusal_for(&self.l.p, None, false, |_| None).or_else(|| rt.closure_refusal(r))
            }
            _ => refusal_for(&self.l.p, rec, false, |r| rt.refusal(r)),
        }
    }
    unsafe fn check(&mut self, op: u32, rec: usize, k: usize, path: *const u8) -> i32 {
        if op == LIVE_LOAD {
            self.l.live_check_load(k, path)
        } else if rec >= dkrt_abi::PROVIDER_BASE {
            self.rt.reload_reset();
            self.l.provider_check(rec, path)
        } else {
            self.l.reload_check(rec, path)
        }
    }
    unsafe fn refusal_detail(&mut self) -> u32 {
        self.l.take_refusal().word()
    }
    fn phase(&mut self, owner: u8) {
        RealOps.phase(owner)
    }
    unsafe fn quiesce(&mut self, rec: usize) -> i32 {
        if rec >= dkrt_abi::PROVIDER_BASE {
            return self.rt.closure_quiesce(rec);
        }
        self.l.reload_quiesce(rec)
    }
    unsafe fn abort(&mut self, rec: usize) -> bool {
        if rec >= dkrt_abi::PROVIDER_BASE {
            return self.rt.closure_abort(rec);
        }
        self.l.reload_abort(rec)
    }
    unsafe fn menu_built(&mut self, rec: usize) -> bool {
        if rec >= dkrt_abi::PROVIDER_BASE {
            return self.rt.closure_menu_built(rec);
        }
        RealOps.menu_built(rec)
    }
    unsafe fn reload_service(&mut self, rec: usize, path: *const u8) -> Change {
        self.rt.reload_closure(rec, path)
    }
    unsafe fn unload(&mut self, rec: usize) -> Change {
        self.rt.unload(rec)
    }
    unsafe fn dsp_retained(&mut self, rec: usize) -> bool {
        RealOps.dsp_retained(rec)
    }
    unsafe fn dsp_progress(&mut self) -> u32 {
        RealOps.dsp_progress()
    }
    unsafe fn begin_load(&mut self, k: usize) {
        RealOps.begin_load(k)
    }
    unsafe fn load(&mut self, op: u32, rec: usize, k: usize, path: *const u8) -> i32 {
        let r = if op == LIVE_LOAD {
            self.rt.live_load(k, path)
        } else {
            self.rt.reload_load(rec, path)
        };
        account_load(k, path, r, self.l.missing(), &self.l.last_name);
        r
    }
    unsafe fn may_sweep(&mut self) -> bool {
        refusal_for(&self.l.p, None, false, |_| None).is_none()
    }
    unsafe fn sweep(&mut self) -> i32 {
        self.rt.sweep()
    }
    unsafe fn unloaded(&mut self, k: usize) {
        self.l.retire_index(k);
    }
    unsafe fn retire(&mut self, k: usize) {
        self.l.retire_index(k);
    }
    unsafe fn dsp_result(&mut self, k: usize) -> Option<i32> {
        RealOps.dsp_result(k)
    }
    unsafe fn cancel_dsp(&mut self, rec: usize, code: i32) -> bool {
        self.rt.cancel_dsp(rec, code)
    }
    unsafe fn on_loaded(&mut self, rec: usize) {
        RealOps.on_loaded(rec)
    }
    unsafe fn finish(&mut self, ok: bool, changed: bool) {
        RealOps.finish(ok, changed)
    }
    fn blocks(&mut self) -> Option<u32> {
        RealOps.blocks()
    }
    unsafe fn next_op(&mut self) -> u32 {
        self.rt.next_op()
    }
    unsafe fn enter_op(&mut self, op: u32) {
        self.rt.enter_op(op)
    }
    unsafe fn leave_op(&mut self) {
        self.rt.leave_op()
    }
}
