//! The service with its hooks' record and the fake.
use crate::*;
use dkrt_svc_project::*;

/// The service, its hooks' record and the fake: `tick` and the I/O task by hand.
pub(crate) struct Rig {
    pub(crate) p: Box<ProjectService<Fake>>,
    /// The test names the live project's record itself (`live`); otherwise a stock save gives the live mirror the slot's record, as the save does.
    live_named: bool,
    /// The live project's name when stock changed it and no save has written the mirror since (a menu rename); else the mirror's.
    live_name: Option<[u8; 16]>,
}

impl Rig {
    pub(crate) fn new() -> Rig {
        let mut f = Fake::new();
        // the live mirror's stamp
        f.recs.insert(
            0x80,
            SlotRecord {
                name: n16(b"live"),
                stamp: 0xaaaa_0001,
            },
        );
        Rig {
            p: Box::new(ProjectService::new(f)),
            live_named: false,
            live_name: None,
        }
    }
    /// A new service starts over the same card, as at the boot or after a power cut: the old service, its write job and the hooks' record are gone, `import_state` has nothing
    /// carried.
    pub(crate) fn restart(&mut self) {
        let mut fake = std::mem::replace(self.f(), Fake::new());
        fake.hooks = Box::new(HookRecord::default());
        fake.store_job = Box::new(StoreJob::new());
        *self.p = ProjectService::new(fake);
        self.p.import_state(None);
    }
    /// The fake, which is the service's host.
    pub(crate) fn f(&mut self) -> &mut Fake {
        self.p.host()
    }
    /// The fake, to read.
    pub(crate) fn fr(&self) -> &Fake {
        self.p.host_ref()
    }
    pub(crate) fn rec(&mut self, slot: u32, name: &[u8], stamp: u32) {
        self.f().recs.insert(
            slot,
            SlotRecord {
                name: n16(name),
                stamp,
            },
        );
    }
    /// Change the hooks' record as a hook would.
    fn edit(&mut self, change: impl FnOnce(&mut Pending)) {
        let hooks = self.f().hook_record();
        let mut record = hooks.read(self.fr());
        change(&mut record);
        hooks.put_back(self.fr(), &record);
    }
    /// The stamp of the live project now (the live mirror's record).
    fn live_stamp(&self) -> u32 {
        self.fr().recs.get(&0x80).map_or(0, |record| record.stamp)
    }
    /// The live project's name now (zeros with no live project).
    fn live_project_name(&self) -> [u8; 16] {
        let mirror = self
            .fr()
            .recs
            .get(&0x80)
            .map_or([0; 16], |record| record.name);
        self.live_name.unwrap_or(mirror)
    }
    /// The stock setter ran for `s`, and the live stamp is read in the hook: when the test named no live record, the loaded project is the slot's own (its stamp is the slot's).
    pub(crate) fn hook_slot(&mut self, s: u32) {
        self.mirror_follows(s);
        let stamp = self.live_stamp();
        self.edit(|p| {
            p.slot_val = s;
            p.slot_stamp = stamp;
            p.slot_flag = 1;
        });
    }
    /// Without a named live record the mirror is the record of the slot that the hook is about.
    fn mirror_follows(&mut self, s: u32) {
        if !self.live_named {
            if let Some(record) = self.fr().recs.get(&s).copied() {
                self.f().recs.insert(0x80, record);
            }
        }
    }
    /// The user loads `slot`, and the stock load gives the project this name and a new live stamp (the live stamp changes at every load).
    pub(crate) fn load_as(&mut self, slot: u32, name: &[u8], stamp: u32) {
        self.live(name, stamp);
        self.load(slot);
    }
    /// The live project's record (the mirror, slot 0x80): its name and the live stamp. A load gives the project a new one; the slot has it after a stock save.
    pub(crate) fn live(&mut self, name: &[u8], stamp: u32) {
        self.live_named = true;
        self.live_name = None;
        self.rec(0x80, name, stamp);
    }
    /// A project whose live stamp is its slot's: no stamp changed at its load, and a stock save finds the live record as the slot's.
    pub(crate) fn rec_live(&mut self, slot: u32, name: &[u8], stamp: u32) {
        self.rec(slot, name, stamp);
        self.live(name, stamp);
    }
    /// Stock's menu rename of the current project, saved in `slot`: the slot's record and the live project get the name; the live mirror's record keeps the old one until a save.
    pub(crate) fn rename_current(&mut self, slot: u32, name: &[u8]) {
        let stamp = self.fr().recs.get(&slot).map_or(0, |record| record.stamp);
        self.live_named = true;
        self.live_name = Some(n16(name));
        self.rec(slot, name, stamp);
    }
    /// The firmware's list has no live record.
    pub(crate) fn live_gone(&mut self) {
        self.live_named = true;
        self.f().recs.remove(&0x80);
    }
    /// The entry of the stock save of `s`, with the live stamp of this moment.
    pub(crate) fn hook_start(&mut self, s: u32) {
        self.mirror_follows(s);
        let (stamp, name) = (self.live_stamp(), self.live_project_name());
        self.edit(|p| {
            p.start_slot = s;
            p.start_stamp = stamp;
            p.start_name = name;
            p.start_flag = u32::from(s <= 127);
        });
    }
    /// A whole stock save as the hooks see it, entry and exit between two passes.
    pub(crate) fn hook_save(&mut self, s: u32) {
        self.hook_start(s);
        self.hook_exit(s);
    }
    /// The exit of a save that wrote its slot.
    pub(crate) fn hook_exit(&mut self, s: u32) {
        self.mirror_follows(s);
        let (stamp, name) = (self.live_stamp(), self.live_project_name());
        self.edit(|p| {
            p.save_slot = s;
            p.save_stamp = stamp;
            p.save_name = name;
            p.save_flag = 1;
        });
    }
    pub(crate) fn hook_clear(&mut self, s: u32) {
        self.edit(|p| p.clear[(s / 8) as usize] |= 1 << (s % 8));
    }
    pub(crate) fn hook_paste(&mut self, s: u32) {
        self.edit(|p| p.paste[(s / 8) as usize] |= 1 << (s % 8));
    }
    /// One UI pass, then the I/O task runs the job that was posted.
    pub(crate) fn pass(&mut self) {
        self.p.pass();
        self.pump();
        self.f().runtime_step();
        for file in std::mem::take(&mut self.f().told) {
            self.p.module_removed(&file);
        }
    }
    pub(crate) fn pump(&mut self) {
        if self.f().posted {
            self.f().posted = false;
            let job = self.f().job();
            let mut n = 0;
            let st = loop {
                // the I/O task: the step works on the job's cell and the fake's files only
                let r = job.io_step(self.p.host());
                if r != IO_MORE {
                    break r;
                }
                n += 1;
                assert!(n <= BUSY_RERUNS + 2);
            };
            if self.f().cut_before_close {
                return;
            }
            job.done(st);
        }
    }
    /// Passes until the service has nothing to do (time does not pass).
    pub(crate) fn settle(&mut self) {
        for _ in 0..200 {
            self.pass();
            if !self.p.busy() && !self.f().posted {
                // one more pass to take what a hook left
                self.p.pass();
                self.pump();
                if !self.p.busy() {
                    return;
                }
            }
        }
        panic!("the service did not settle");
    }
    /// Make `slot` current as a stock load does: the record exists, the setter ran.
    pub(crate) fn load(&mut self, slot: u32) {
        self.hook_slot(slot);
        self.settle();
    }
    pub(crate) fn put(&mut self, k: &[u8], v: &[u8]) -> i32 {
        self.p.scope_put(OWNER, k, v)
    }
    pub(crate) fn get(&self, k: &[u8]) -> Vec<u8> {
        let mut out = [0u8; 64];
        let n = self.p.scope_get(OWNER, k, &mut out);
        assert!(n >= 0, "get {k:?}: {n}");
        out[..n as usize].to_vec()
    }
}
