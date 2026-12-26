//! The loader's verbs on a [`Lifecycle`]: check, load, refuse, unload.
use super::*;

impl<'f, S: Subject> Lifecycle<'f, S> {
    /// The registry walker's check of a section for this one service: the layout (`check_layout`, the walker's own function) against the kinds of the fixture, then the
    /// service's check steps in order.
    pub fn walk_check(&self, sec: &[u8]) -> i32 {
        let r = unsafe {
            check_layout(
                sec.as_ptr(),
                sec.len() as u32,
                self.f.device,
                |service, kind| {
                    (service == self.f.service())
                        .then(|| {
                            self.f
                                .kinds
                                .iter()
                                .find(|k| k.0 == kind)
                                .map(|k| k.1 & !dkrt_sdk::records::KIND_FLAGS)
                        })
                        .flatten()
                },
            )
        };
        if r != OK {
            return r;
        }
        let c = CheckCtx {
            reg: sec.as_ptr(),
            image_size: 0x4000,
        };
        for step in 0..check_step::COUNT {
            let r = unsafe { self.driver.check(&self.core, step, &c) };
            if r != OK {
                self.at.set(
                    CHECK_STEPS
                        .get(step as usize)
                        .copied()
                        .unwrap_or("registry check"),
                );
                return r;
            }
        }
        OK
    }

    /// Load module `m` into record `rec`; the loader's steps. A refusal undoes what was done, as the loader's `fail` does, and is returned.
    pub fn load(&self, rec: usize, m: &Module) -> i32 {
        self.load_staged(rec, m).map(|_| OK).unwrap_or_else(|e| e)
    }

    /// The DSP claim of a load and nothing else: the rows `m` takes are claimed (as `dsp_claim` does for the DSP loader), none is published.
    pub fn claim_only(&self, rec: usize, m: &Module) {
        let core = &self.core;
        core.boot_index.set(m.sel);
        unsafe {
            let (mut job, _fxs, _voices, bank) = self.job(m);
            if m.dsp.bank.is_some() {
                job.bank = bank.as_ptr();
            }
            let mut c = Claim {
                rec,
                job: &mut job,
                base: DSP_BASE,
                byte_shift: DSP_BASE - L2_BYTE_BASE,
                state_at: 0,
            };
            self.driver.dsp_claim(core, &mut c);
        }
        core.boot_index.set(u32::MAX);
    }

    /// `load`, giving the section the walker checked.
    pub fn load_staged(&self, rec: usize, m: &Module) -> Result<Vec<u8>, i32> {
        let core = &self.core;
        core.boot_index.set(m.sel);
        let r = self.load_inner(rec, m);
        core.boot_index.set(u32::MAX);
        if r.is_ok() {
            self.used.set({
                let mut m = self.used.get();
                m.insert(rec);
                m
            });
        }
        self.tables_agree(if r.is_ok() {
            "a load"
        } else {
            "a refused load"
        });
        r
    }

    pub(crate) fn load_inner(&self, rec: usize, m: &Module) -> Result<Vec<u8>, i32> {
        let core = &self.core;
        self.applied.set(0);
        let owner = rec as u8 + 1;
        unsafe {
            let (mut job, _fxs, _voices, bank) = self.job(m);
            if m.dsp.bank.is_some() {
                job.bank = bank.as_ptr();
            }
            let dsp = m.dsp.any();
            if dsp {
                let r = self.driver.dsp_admit(core, &job);
                if r != OK {
                    self.at.set("dsp admit");
                    return Err(r);
                }
                let mut c = Claim {
                    rec,
                    job: &mut job,
                    base: DSP_BASE,
                    byte_shift: DSP_BASE - L2_BYTE_BASE,
                    state_at: 0,
                };
                self.driver.dsp_claim(core, &mut c);
            }
            // the core gives the tables of the module that loads now: none until its `init` puts them there
            core.declared.borrow_mut().remove(&owner);
            core.running.set(owner);
            core.source.set(owner);
            // the loader's scratch for the services' builder calls: placed before `init`, freed after the commit (at the end of this load)
            let keys = (m.keys)();
            let mut scratch_block =
                std::vec![0u128; self.driver.scratch_bytes(core, &keys).div_ceil(16)];
            let scratch_len = self.driver.scratch_bytes(core, &keys);
            let scratch =
                core::slice::from_raw_parts_mut(scratch_block.as_mut_ptr() as *mut u8, scratch_len);
            self.driver.module_begin(core, rec, &keys, scratch);
            let mut init = Init {
                core,
                rec,
                kinds: self.f.kinds,
                records: Vec::new(),
                err: 0,
            };
            (m.init)(&mut init);
            core.running.set(0);
            core.source.set(0);
            // an `init` may set what a firmware call answers (a module whose native page registration fails); it lasts for this load
            let staged = self.stage(rec, m, &init);
            core.fw_result.set(0);
            match staged {
                Ok(sec) => {
                    self.publish(rec);
                    self.driver.on_loaded(core, rec);
                    Ok(sec)
                }
                Err(e) => {
                    self.driver.remove(core, owner);
                    core.tables().vacate(PackageId(owner - 1), false);
                    if dsp {
                        self.driver.dsp_clear(core, rec);
                        self.driver.dsp_release(core, rec);
                    }
                    Err(e)
                }
            }
        }
    }

    /// The walker's apply of a section it applied already (`sec`, as `load_staged` gave it) for the module record `rec`: the loader never does it, a service that is told twice
    /// about one consumer must not change. No undo follows a refusal: the answer is the service's.
    pub fn apply_again(&self, rec: usize, sec: &[u8]) -> i32 {
        let c = ApplyCtx {
            owner: rec as u8 + 1,
            reg: sec.as_ptr(),
            base: BASE,
            size: 0x4000,
        };
        self.core.boot_index.set(u32::MAX);
        let mut r = unsafe { self.driver.apply(&self.core, &c) };
        if r == OK {
            // SAFETY: `sec` is a registry section the walker checked
            unsafe {
                each_record(sec.as_ptr(), |service, kind, b| {
                    if r == OK && service == self.f.service() {
                        r = self.driver.apply_record(&self.core, kind, b, &c);
                    }
                });
            }
        }
        r
    }

    /// The DSP loader's row publication: the steps of each row go out over the link and mark the row published.
    unsafe fn publish(&self, rec: usize) {
        let core = &self.core;
        let mut step = 0;
        let mut seq = Sequence::new();
        loop {
            let mut want = step;
            let Some(w) = self.driver.dsp_row_step(core, rec, &mut want, true) else {
                break;
            };
            seq.push(w.win, w.word, w.value);
            if let Some(p) = w.published {
                *p = 1;
            }
            if w.last {
                assert!(core.link_run(Owner::Loader, &seq), "the link takes the row");
                seq = Sequence::new();
            }
            step += 1;
        }
    }

    /// Take module record `rec` down: the DSP rows cleared, the services' `remove`, the DSP range released.
    pub fn unload(&self, rec: usize) {
        let core = &self.core;
        unsafe {
            assert!(self.driver.dsp_clear(core, rec), "the DSP rows clear");
            self.driver.remove(core, rec as u8 + 1);
            // the lifecycle's next step: the platform tables vacate the module's rows (free at once)
            core.tables().vacate(PackageId(rec as u8), false);
            self.driver.dsp_release(core, rec);
        }
        core.declared.borrow_mut().remove(&(rec as u8 + 1));
        self.used.set({
            let mut m = self.used.get();
            m.remove(rec);
            m
        });
        self.tables_agree("an unload");
    }

    /// At an idle point (the loader idle, the boot over, no load pending) a service that parks the rows of absent modules has one placeholder for each number it holds that no
    /// module has: one pass of its tick, then the placeholders equal those numbers (`Fixture::absent_rows`).
    pub fn expect_all_parked(&self) {
        let Some(absent) = self.f.absent_rows else {
            return;
        };
        unsafe {
            self.driver
                .tick(&self.core, dkrt_abi::service::tick_phase::LAST)
        };
        let (rows, held) = absent(&self.core);
        assert_eq!(
            rows,
            held,
            "{} ({}): placeholder rows against the numbers held for absent modules at an idle point",
            self.f.name,
            profile(self.f)
        );
    }

    /// The service's `check` steps over a staged section, for the check that nothing is written: the snapshot before and after.
    pub fn check_only(&self, sec: &[u8]) -> i32 {
        self.walk_check(sec)
    }
}
