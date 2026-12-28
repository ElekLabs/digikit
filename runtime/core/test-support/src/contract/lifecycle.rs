//! A fake core with one service loaded the way the loader loads its modules.
use super::fixture::resolve_word;
use super::*;

mod job;
mod load;

/// The registry check of a load, with what it did to the core.
pub struct CheckRun {
    pub(crate) before: Snapshot,
    pub(crate) after: Snapshot,
    pub(crate) calls: usize,
    pub(crate) result: i32,
}

/// A fake core with one service loaded the way the loader loads its modules.
pub struct Lifecycle<'f, S: Subject> {
    pub core: FakeCore,
    pub(crate) f: &'f Fixture,
    /// How many records of the last load were applied (and written) before the walk ended.
    pub(crate) applied: core::cell::Cell<u32>,
    /// The module records that are loaded now: what the core's record table says is used when it checks the services' tables.
    pub(crate) used: core::cell::Cell<RecordMask>,
    /// The step of the last load that refused the module (for the failure messages).
    pub(crate) at: core::cell::Cell<&'static str>,
    /// The last run of the registry check inside a load: the state before and after it, the core calls it made and its answer.
    pub(crate) check_run: core::cell::RefCell<Option<CheckRun>>,
    pub driver: S::Driver,
}

/// The names of the check steps, for the failure messages.
const CHECK_STEPS: [&str; 8] = [
    "check COUNTS",
    "check ACTIONS",
    "check NATIVE",
    "check EFFECTS",
    "check DEVICE",
    "check RECORDS",
    "check OWNERS",
    "check ROWS",
];

/// The base address a module's image has in the host runs (any address that has room for the module).
const BASE: u32 = 0x4000;
/// The base of the DSP range: the effect claim computes program counters from it.
const DSP_BASE: u32 = L2_BYTE_BASE + 0x1000;

/// A case leaves the service as it found it, whatever the case did and also when it panicked: every owner is removed and every DSP slot released, the same steps `new` takes at its
/// start. Cases of one process (plain `cargo test`) share the service's statics, so one that ended with a module loaded would start the next case dirty.
impl<S: Subject> Drop for Lifecycle<'_, S> {
    fn drop(&mut self) {
        // a failure here must not hide the panic of the case that is unwinding
        let _ = std::panic::catch_unwind(core::panic::AssertUnwindSafe(|| {
            for owner in 1..=REC_CEIL as u8 {
                unsafe { self.driver.remove(&self.core, owner) };
            }
            for rec in 0..REC_CEIL {
                unsafe { self.driver.dsp_release(&self.core, rec) };
            }
        }));
    }
}

impl<'f, S: Subject> Lifecycle<'f, S> {
    /// A core of the fixture's profile, and every owner's `remove` once (the service's statics start empty).
    pub fn new(f: &'f Fixture) -> Self {
        Self::with_image(f, |_| {})
    }

    /// `new` with `extra` applied to the core after the fixture's image, before the service's first `remove` and settle.
    pub fn with_image(f: &'f Fixture, extra: impl FnOnce(&mut FakeCore)) -> Self {
        assert_locked("a Lifecycle started");
        // a core starts with the service's row tables as linked (zero), as it starts with a zero `DspState`
        (f.rows.reset)();
        let mut core = FakeCore::new();
        core.device = f.device;
        (f.image)(&mut core);
        extra(&mut core);
        let driver = <S::Driver as Driver>::start(&core);
        let l: Lifecycle<'f, S> = Lifecycle {
            core,
            f,
            applied: core::cell::Cell::new(0),
            used: core::cell::Cell::new(RecordMask::EMPTY),
            at: core::cell::Cell::new(""),
            check_run: core::cell::RefCell::new(None),
            driver,
        };
        for owner in 1..=REC_CEIL as u8 {
            unsafe { l.driver.remove(&l.core, owner) };
        }
        // a service that keeps DSP-side state per record (the samples client slots) frees it in `dsp_release`, which `remove` does not reach
        for rec in 0..REC_CEIL {
            unsafe { l.driver.dsp_release(&l.core, rec) };
        }
        // the boot: the services settle once over the keys of the selection, before the first module loads
        let mut backing = SettleBacking::new();
        let mut sel = backing.ctx();
        let mut mods = std::vec![&f.a, &f.b, &f.bad];
        mods.extend(f.bad_late.as_ref().map(|l| &l.bad));
        for (i, m) in mods.iter().enumerate() {
            let k = (m.keys)();
            sel.count = i + 1;
            for (service, kind, keys) in k.groups() {
                for key in keys {
                    sel.add_key(i, service, kind, *key);
                }
            }
            for (kind, keys) in m.groups {
                l.core.set_keys(i as u32, f.service(), *kind, keys);
            }
        }
        unsafe { l.driver.settle(&l.core, &sel) };
        l
    }

    /// Run `Provider::settle` again over the keys of `mods`, the modules that are loaded now, in selection order: what a reload does before it loads the new file.
    pub fn settle_over(&self, mods: &[&Module]) {
        let mut backing = SettleBacking::new();
        let mut sel = backing.ctx();
        for (i, m) in mods.iter().enumerate() {
            let k = (m.keys)();
            sel.count = i + 1;
            for (service, kind, keys) in k.groups() {
                for key in keys {
                    sel.add_key(i, service, kind, *key);
                }
            }
            for (kind, keys) in m.groups {
                self.core.set_keys(i as u32, self.f.service(), *kind, keys);
            }
        }
        unsafe { self.driver.settle(&self.core, &sel) };
    }

    /// One UI pass: each phase of the service's tick, then what it sent on the link goes out.
    pub fn pass(&self) {
        use dkrt_abi::service::tick_phase;
        for phase in [tick_phase::EARLY, tick_phase::LATE, tick_phase::LAST] {
            unsafe { self.driver.tick(&self.core, phase) };
        }
        // SAFETY: the fake's link over its own memory
        unsafe { self.core.link.borrow_mut().pump() };
    }

    /// The service's own view of its state, for the checks that compare it.
    pub fn snapshot(&self) -> Snapshot {
        let core = &self.core;
        let d = core.dsp();
        let dsp = unsafe {
            core::slice::from_raw_parts(
                d as *const DspState as *const u8,
                core::mem::size_of::<DspState>(),
            )
        }
        .to_vec();
        let mut link = BTreeMap::new();
        for w in core.link.borrow().t.wire.iter() {
            let v = u32::from_le_bytes([w.bytes[0], w.bytes[1], w.bytes[2], w.bytes[3]]);
            link.insert((w.win, w.dst), v);
        }
        link.retain(|_, v| *v != 0);
        let mut live = core.link.borrow().live_words();
        live.sort();
        let reqs = core.link.borrow().requests_in_use();
        let mut settings = core.settings.borrow().clone();
        settings.sort();
        let pools: Vec<(u32, u16, u16)> = core
            .tables()
            .tables()
            .report()
            .map(|t| (t.name, t.capacity, t.leased))
            .collect();
        if let Some(absent) = self.f.absent_rows {
            let (rows, held) = absent(core);
            assert!(
                rows <= held,
                "{}: {rows} placeholder rows for {held} numbers held for absent modules",
                self.f.name
            );
        }
        // a word that holds an address inside the owner object (the firmware's rows point at strings of it) is its offset with the tag: another driver's owner is at another address
        let owner = self.driver.owner(core);
        let relative = |v: u32| resolve_word(owner.as_ref(), v);
        Snapshot {
            mem: core
                .mem
                .borrow()
                .iter()
                .filter(|(_, v)| **v != 0)
                .map(|(k, v)| (*k, relative(*v)))
                .collect(),
            dsp,
            rows: (self.f.rows.bytes)(),
            live,
            reqs,
            enable: self
                .f
                .enable
                .iter()
                .map(|k| link.get(&(k.0, k.1)).copied().unwrap_or(0))
                .collect(),
            link,
            settings,
            pools,
            state: core.within(|| (self.f.state)(core)),
            survives: Survivors(
                self.f
                    .survives
                    .map_or_else(Vec::new, |f| core.within(|| f(core))),
            ),
        }
    }

    /// The core's check of the services' tables (invariant 3, `Describe::table_check`) with the records that are loaded now: the loader runs it at the end of every load
    /// attempt and every unload, and so does the suite. A mismatch fails the case.
    pub fn tables_agree(&self, after: &str) {
        let mut fault = TableFault::default();
        let r = unsafe {
            self.driver
                .table_check(&self.core, &self.used.get(), &mut fault)
        };
        assert_eq!(
            r,
            0,
            "{} ({}): the service's tables disagree with the loaded records after {after}: {fault:?}",
            self.f.name,
            profile(self.f)
        );
    }

    /// `S::declare`: the kinds it names.
    pub fn declared(&self) -> Declare {
        let mut d = Declare::new();
        unsafe { self.driver.declare(&mut d) };
        d
    }
}
