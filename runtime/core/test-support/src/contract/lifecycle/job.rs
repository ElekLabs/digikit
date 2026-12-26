//! The job a module's load stands for: its sections as the packer writes them.
use super::*;

impl<'f, S: Subject> Lifecycle<'f, S> {
    pub(crate) fn job(&self, m: &Module) -> (Job, Vec<u8>, Vec<u8>, [u8; 32]) {
        let mut fxs = std::vec![0u8; FX_REC as usize * m.dsp.fxs as usize];
        let mut voices = std::vec![0u8; VOICE_V3 as usize * m.dsp.voices as usize];
        let keys = (m.keys)();
        let mach: &[u32] = keys
            .groups()
            .find(|g| g.0 == self.f.service())
            .map_or(&[], |g| g.2);
        let salt = m.dsp.salt;
        for i in 0..m.dsp.voices as usize {
            let e = VOICE_V3 as usize * i;
            let key = mach.get(i).copied().unwrap_or(0);
            let mut put =
                |at: u32, v: u32| voices[e + at as usize..][..4].copy_from_slice(&v.to_be_bytes());
            put(VOICE_TYPE, key);
            put(VOICE_ENTRY, 0x40 + 4 * salt);
            if salt != 0 {
                put(VOICE_NOTE_ON, 0x80 + 4 * salt);
                put(VOICE_STATE_BYTES, 16 * salt);
                put(VOICE_CLEAR_BYTES, 8 * salt);
                put(VOICE_VOICES, 1);
                put(VOICE_LATCH, salt);
                for k in 0..8 {
                    put(
                        VOICE_V3_RANGES + 4 * k,
                        salt * (k + 1) | (salt * (k + 2)) << 16,
                    );
                }
            }
        }
        for i in 0..m.dsp.fxs as usize {
            let e = FX_REC as usize * i;
            let mut put =
                |at: u32, v: u32| fxs[e + at as usize..][..4].copy_from_slice(&v.to_be_bytes());
            if salt != 0 {
                put(FX_PROCESS, 0x100 + 2 * salt);
                put(FX_DESC, 0x200 + 4 * salt);
                put(FX_STATE, 16 * salt + 8);
                for k in 0..8 {
                    put(FX_PARAMS + 4 * k, salt * (k + 1));
                }
            }
        }
        let mut j = Job::empty();
        j.fxs = fxs.as_mut_ptr();
        j.nfx = m.dsp.fxs;
        j.voices = voices.as_mut_ptr();
        j.nvoice = m.dsp.voices;
        j.vstride = VOICE_V3;
        // the track-table record of a DSP section (little-endian words): kind 2, the local id, the offsets of its records and control sets
        let mut bank = [0u8; 32];
        if let Some(local) = m.dsp.bank {
            for (i, w) in [2u32, local, 0x100, 0x200].iter().enumerate() {
                bank[i * 4..i * 4 + 4].copy_from_slice(&w.to_le_bytes());
            }
        }
        (j, fxs, voices, bank)
    }

    /// The services' part of one module's load, up to the walker's apply; returns the section the walker checked, or the refusal.
    pub(crate) unsafe fn stage(&self, rec: usize, m: &Module, init: &Init) -> Result<Vec<u8>, i32> {
        let core = &self.core;
        let keys = (m.keys)();
        // the image is read in place, as the loader's placed block is
        let image = core::ptr::NonNull::from(init.image.as_slice()).cast::<u8>();
        let sink_ctx = |phase: u32, sink: *mut RecordSink, keys: &KeysCopy| {
            let ctx = ModuleCommitCtx::new(
                phase,
                BASE,
                0x4000,
                unsafe { &*(keys as *const KeysCopy) },
                sink,
            );
            // SAFETY: `init` holds the image and the items for the whole of this call, and the services only read them
            unsafe { ctx.with_image(image, init.image.len() as u32, &init.exports) }
        };
        let generic = |o: &mut RecordSink| {
            for (kind, body) in &init.records {
                o.head(self.f.service(), *kind, 8 + body.len());
                o.bytes(body);
            }
        };
        self.at.set("init");
        if init.err != 0 {
            return Err(init.err);
        }
        self.at.set("commit, prepare");
        let mut sink = RecordSink::measure();
        let r = self.driver.module_commit(
            core,
            rec,
            &sink_ctx(commit_phase::PREPARE, &mut sink, &keys),
        );
        if r != OK {
            return Err(r);
        }
        generic(&mut sink);
        self.at.set("commit, write");
        let (size, count) = (sink.at, sink.count);
        let mut buf = std::vec![0u8; size];
        let mut out = if size > RecordSink::HEADER {
            RecordSink::over(buf.as_mut_ptr(), size)
        } else {
            RecordSink::over(core::ptr::null_mut(), 0)
        };
        let r =
            self.driver
                .module_commit(core, rec, &sink_ctx(commit_phase::WRITE, &mut out, &keys));
        if r != OK {
            return Err(r);
        }
        generic(&mut out);
        if size > RecordSink::HEADER {
            if out.at != size || out.count != count {
                return Err(E_FORMAT); // a service wrote another size than it measured
            }
            for (at, word) in [
                (0, 0x444b_5247u32),
                (4, dkrt_abi::regcheck::VERSION),
                (8, self.f.device),
                (12, count),
            ] {
                buf[at..at + 4].copy_from_slice(&word.to_be_bytes());
            }
            self.at.set("registry check");
            let before = self.snapshot();
            let calls = core.calls().len();
            let r = self.walk_check(&buf);
            *self.check_run.borrow_mut() = Some(CheckRun {
                before,
                after: self.snapshot(),
                calls: core.calls().len() - calls,
                result: r,
            });
            if r != OK {
                return Err(r);
            }
        }
        self.at.set("commit, declare");
        let r =
            self.driver
                .module_commit(core, rec, &sink_ctx(commit_phase::DECLARE, &mut out, &keys));
        if r != OK {
            return Err(r);
        }
        if size > RecordSink::HEADER {
            let owner = rec as u8 + 1;
            let c = ApplyCtx {
                owner,
                reg: buf.as_ptr(),
                base: BASE,
                size: 0x4000,
            };
            self.at.set("apply");
            self.applied.set(0);
            let mut r = self.driver.apply(core, &c);
            if r == OK {
                each_record(buf.as_ptr(), |service, kind, b| {
                    if r == OK && service == self.f.service() {
                        r = self.driver.apply_record(core, kind, b, &c);
                        if r == OK {
                            self.applied.set(self.applied.get() + 1);
                        }
                    }
                });
            }
            if r != OK {
                return Err(r);
            }
        } else {
            // a consumer without records: a provider is told
            self.applied.set(0);
            self.driver.attach_without_records(core, rec as u8 + 1);
        }
        Ok(buf)
    }
}
