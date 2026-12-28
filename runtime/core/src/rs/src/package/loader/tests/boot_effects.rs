//! What a boot and the live job do to the world, over the real `boot::run` and `reload::Job` and fixed fixture files: the order of the starts, the writes to the firmware and
//! their mask and flushes, the links between the files, the writes to the card, and what a refusal or a take-down leaves.
//!
//! The fixtures are made here, so no size, address or version of a real service is in a check: two services (`low`, and `high` that needs it, one hook each), a port
//! file with the two hook sites, and two modules (`plain`, and `user` that needs `high` and imports its export). A record is named by its file.
use super::assembly_tests::clean;
use super::host_boot_env::HostBootEnv;
use super::host_ops::HostOps;
use super::*;
use crate::fake_platform::card_reset;
use crate::package::reload::{step, Job};
use std::string::String;

type Rt = crate::package::lifecycle::Rt<FakePlatform, FakeImages, FakeRegistry>;

const PLAIN: &[u8] = b"mods/plain.dkm\0";
const USER: &[u8] = b"mods/user.dkm\0";
const SITE_HIGH: u32 = 0x400b_1000;
/// The image of each fixture: `init` at 0, `fini` at 4, the hook entry of a service at 16, its export at 8, the import word of `user` at 12.
const IMAGE: u32 = 32;
const HOOK_ENTRY: u32 = 16;
const EXPORT: u32 = 8;
const IMPORT_WORD: usize = 12;
const EXPORT_NAME: &str = "dk_high_ping";
const PLAIN_AT: usize = 0;
const USER_AT: usize = 1;

/// A service `name` with a hook on `site`, the needs `needs`, and the export `export` if it has one.
fn service(
    name: &str,
    site: &str,
    needs: &[&str],
    export: Option<&str>,
) -> (Vec<u8>, &'static [(u16, u32, u32)]) {
    use dkheader::{name_hash, Pair, Table};
    let exports: Vec<Pair> = export
        .iter()
        .map(|e| Pair {
            a: name_hash(e),
            b: EXPORT,
        })
        .collect();
    // a service with a hook needs the port file, which holds its site
    let needs: Vec<dkheader::Need> = [need("port", 0x000100)]
        .into_iter()
        .chain(needs.iter().map(|n| need(n, 0x000802)))
        .collect();
    let table = Table {
        provides: &[Pair {
            a: name_hash(name),
            b: 0x000802,
        }],
        needs: &needs,
        exports: &exports,
        hooks: &[Pair {
            a: name_hash(site),
            b: HOOK_ENTRY,
        }],
        ..Default::default()
    };
    let mut items = vec![(
        dkrt_abi::service::Declare::HOOK,
        name_hash(site),
        HOOK_ENTRY,
    )];
    if let Some(e) = export {
        items.push((dkrt_abi::service::Declare::EXPORT, name_hash(e), EXPORT));
    }
    (
        named(service_file(&table, 0), name),
        Box::leak(items.into_boxed_slice()),
    )
}

/// `file` with `name` as its header name.
fn named(mut file: Vec<u8>, name: &str) -> Vec<u8> {
    let at = dkheader::H_NAME as usize;
    file[at..at + name.len()].copy_from_slice(name.as_bytes());
    seal(&mut file);
    file
}

fn need(service: &str, min_version: u32) -> dkheader::Need {
    dkheader::Need {
        service: dkheader::name_hash(service),
        min_version,
        hard: true,
    }
}

/// The port file of the image with the raw sites `sites`, and no background tasks (`absent_task_names`): the installer has no task to wait for.
fn port(sites: &[(&str, u32)]) -> Vec<u8> {
    use dkheader::{name_hash, Pair, SiteRec, Table};
    let mut recs: Vec<SiteRec> = sites
        .iter()
        .map(|&(name, addr)| SiteRec {
            hash: name_hash(name),
            addr,
            len: STOCK.len() as u16,
            kind: dkheader::SITE_RAW,
            flags: 0,
            check: check8(&STOCK),
        })
        .collect();
    recs.sort_by_key(|r| r.hash);
    let table = Table {
        provides: &[Pair {
            a: name_hash("port"),
            b: 0x000100,
        }],
        fw: &[FW_ID],
        names: &absent_task_names(),
        sites: &recs,
        ..Default::default()
    };
    let mut file = service_file_of(module_file(), &table, 0);
    put(&mut file, dkheader::H_ROLE, 2);
    put(&mut file, dkheader::H_BSS, IMAGE);
    put(&mut file, dkheader::H_INIT, dkheader::NONE);
    put(&mut file, dkheader::H_FINI, dkheader::NONE);
    // the port's image is one `rts`
    file[IMAGE_OFF..IMAGE_OFF + 2].copy_from_slice(&[0x4e, 0x75]);
    seal(&mut file);
    file
}

/// A loader whose store holds the fixtures, with the stock bytes at both sites, and the lifecycle over it. Boxed: the watch of the platform's calls points into the loader.
struct World {
    l: Box<Fake>,
    rt: Box<Rt>,
    job: Job,
    /// The sector writes that the selection record of the test itself made, before the boot.
    written: usize,
    /// The boot reads the project's settings through the runtime's own platform: a blank card answers.
    _card: crate::host_io::CardGuard,
}

impl World {
    unsafe fn new() -> World {
        let (low, low_items) = service("low", "hook.low", &[], None);
        let (high, high_items) = service("high", "hook.high", &["low"], Some(EXPORT_NAME));
        let user = named(
            consumer_file_with_import(
                &dkheader::Table {
                    needs: &[need("high", 0x000802)],
                    ..Default::default()
                },
                EXPORT_NAME.as_bytes(),
            ),
            "user",
        );
        let port = port(&[("hook.low", SITE), ("hook.high", SITE_HIGH)]);
        let files: &'static [(&'static str, &'static [(u16, u32, u32)])] =
            Box::leak(Box::new([("low", low_items), ("high", high_items)]));
        let mut l = Box::new(loader_of(Init::DeclareByName(files), Vec::new()));
        l.m.files.clear();
        for (path, file) in [
            (PLAIN, named(module_file(), "plain")),
            (USER, user),
            (b"services/low.dks\0".as_slice(), low),
            (b"services/high.dks\0".as_slice(), high),
            (PORT_PATH, port),
        ] {
            l.m.files.insert(path[..path.len() - 1].to_vec(), file);
        }
        l.p.put_code(SITE, &STOCK);
        l.p.put_code(SITE_HIGH, &STOCK);
        set_fw_id(&l, Some(FW_ID));
        l.r.real_rows = true;
        l.m.watch = &l.p.calls;
        card_reset();
        *crate::boot::info() = dkrt_abi::resident::BootSummary::zero();
        let rt = Box::new(Rt::new(&mut *l as *mut _));
        World {
            l,
            rt,
            job: Job::new(),
            written: 0,
            _card: crate::host_io::CardGuard::install(),
        }
    }

    /// One boot with the selection `plain`, `user`, the record's flags `flags`.
    unsafe fn boot(&mut self, flags: u32) {
        let mut rec = dkrt_sdk::sel::Record::empty();
        rec.count = 2;
        rec.flags = flags;
        rec.paths[PLAIN_AT][..PLAIN.len()].copy_from_slice(PLAIN);
        rec.paths[USER_AT][..USER.len()].copy_from_slice(USER);
        assert_eq!(crate::selection::update_with(&self.l.p, rec, 0, false), OK);
        self.written = self.l.p.writes.borrow().len();
        crate::boot::run(&HostBootEnv::new(&mut self.l, &mut self.rt));
    }

    /// One run of the live job `op` on the file at `path`, polled to its end: the job's result.
    unsafe fn live(&mut self, op: u32, path: &[u8]) -> i32 {
        let mut ops = HostOps {
            l: &mut self.l,
            rt: &mut self.rt,
        };
        let queued = self.job.queue(&mut ops, op, path.as_ptr());
        if queued != OK {
            return queued;
        }
        for _ in 0..8000 {
            if self.job.phase != 1 {
                break;
            }
            self.job.poll(&mut ops);
            ops.l.p.tick(25);
        }
        assert_eq!(
            (self.job.phase, self.job.step),
            (2, step::DONE),
            "the job ends"
        );
        self.job.result
    }

    unsafe fn name(&self, rec: usize) -> String {
        records::module(rec)
            .name
            .iter()
            .take_while(|b| **b != 0)
            .map(|b| *b as char)
            .collect()
    }

    /// The record of the loaded file `name`.
    unsafe fn record(&self, name: &str) -> Option<usize> {
        (0..crate::state::REC_MAX).find(|&r| records::module(r).used != 0 && self.name(r) == name)
    }

    /// The image base of the loaded file `name`.
    unsafe fn base(&self, name: &str) -> u32 {
        records::module(self.record(name).expect(name)).base
    }

    /// The names of the loaded files, sorted. The port file has no name of its own here.
    unsafe fn loaded(&self) -> Vec<String> {
        let mut names: Vec<String> = (0..crate::state::REC_MAX)
            .filter(|&r| records::module(r).used != 0 && records::module(r).fini != 0)
            .map(|r| self.name(r))
            .collect();
        names.sort();
        names
    }

    /// The names whose `init` (or `fini`, with `fini`) was entered since entry `from`, in order.
    unsafe fn entered(&self, from: usize, fini: bool) -> Vec<String> {
        // a record that is gone has no name any more: the `fini` checks name records before the take-down
        self.l.m.entered[from..]
            .iter()
            .filter(|e| e.0 == fini)
            .map(|e| self.name(e.1))
            .collect()
    }

    /// The `(record, platform calls before it)` of the only `init` or `fini` of record `rec` since entry `from`.
    fn entry_of(&self, from: usize, fini: bool, rec: usize) -> usize {
        let at: Vec<usize> = self.l.m.entered[from..]
            .iter()
            .filter(|e| e.0 == fini && e.1 == rec)
            .map(|e| e.2)
            .collect();
        assert_eq!(at.len(), 1, "one call of record {rec} (fini: {fini})");
        at[0]
    }

    fn calls(&self) -> Vec<PlatformCall> {
        self.l.p.calls.borrow().clone()
    }

    fn site(&self, addr: u32) -> [u8; 6] {
        let mut out = [0; 6];
        unsafe { self.l.p.read_code(addr, &mut out) };
        out
    }

    /// The hook at `site` jumps to the hook entry of the image at `base`.
    fn assert_hooked(&self, site: u32, base: u32) {
        let now = self.site(site);
        assert_eq!(now[..2], [0x4e, 0xf9], "a jump at {site:#x}");
        assert_eq!(now[2..], (base + HOOK_ENTRY).to_be_bytes());
    }

    /// The index in the platform log of the first write of the firmware at `addr`, from call `from`.
    fn write_of(&self, from: usize, addr: u32) -> usize {
        from + self.calls()[from..]
            .iter()
            .position(|c| matches!(c, PlatformCall::Write { addr: a, .. } if *a == addr))
            .expect("the site is written")
    }
}

/// Every write of the firmware is made with the interrupts masked (never nested), and the lines it covers are flushed after it and before the mask is given back.
fn assert_masked_and_flushed(calls: &[PlatformCall]) {
    let mut masked = false;
    let mut dirty: Vec<(u32, u32)> = Vec::new();
    for call in calls {
        match *call {
            PlatformCall::Mask => {
                assert!(!masked, "a mask inside a mask");
                masked = true;
            }
            PlatformCall::Restore => {
                assert!(masked, "a restore without a mask");
                assert_eq!(dirty, [], "written and not flushed under the mask");
                masked = false;
            }
            PlatformCall::Write { addr, len } => {
                assert!(masked, "a write at {addr:#x} with the interrupts on");
                dirty.push((addr, len));
            }
            PlatformCall::Word { addr, .. } => {
                assert!(masked, "a slot word at {addr:#x} with the interrupts on");
                dirty.push((addr, 4));
            }
            PlatformCall::Flush { addr, len } => {
                dirty.retain(|&(a, n)| a < addr || a + n > addr + len);
            }
        }
    }
    assert!(!masked, "the mask is given back");
}

/// The image of record `rec` was flushed before its `init` was entered (`at`: the platform calls made before that).
unsafe fn assert_flushed_before_init(w: &World, from: usize, rec: usize) {
    let at = w.entry_of(from, false, rec);
    let base = records::module(rec).base;
    assert!(
        w.calls()[..at].iter().any(
            |c| matches!(*c, PlatformCall::Flush { addr, len } if addr == base && len >= IMAGE)
        ),
        "{}: `init` before the flush of its image",
        w.name(rec)
    );
}

#[test]
fn a_boot_starts_a_service_after_the_services_it_needs_and_before_its_users() {
    let _g = clean();
    unsafe {
        let mut w = World::new();
        w.boot(0);
        assert_eq!(w.entered(0, false), ["low", "high", "plain", "user"]);
        assert_eq!(w.loaded(), ["high", "low", "plain", "user"]);
        let info = crate::boot::info();
        assert_eq!((info.safe, info.count, info.loaded), (0, 2, 2));
    }
}

#[test]
fn a_boot_records_each_file_and_links_the_files_that_use_another() {
    let _g = clean();
    unsafe {
        let mut w = World::new();
        w.boot(0);
        for (name, path) in [("plain", PLAIN), ("user", USER)] {
            let rec = w.record(name).unwrap();
            assert_eq!(&records::path(rec)[..path.len()], path);
            assert_eq!(records::module(rec).fini, w.base(name) + 4);
        }
        // the import word of `user` holds the address of `high`'s export, plus the addend 4 of the file
        let user = w.base("user");
        let at = w.l.m.live.iter().find(|b| b.0 == user).unwrap();
        let bytes = core::slice::from_raw_parts(at.1.as_ptr() as *const u8, IMAGE as usize);
        let word = u32::from_be_bytes(bytes[IMPORT_WORD..IMPORT_WORD + 4].try_into().unwrap());
        assert_eq!(word, w.base("high") + EXPORT + 4);
        w.assert_hooked(SITE, w.base("low"));
        w.assert_hooked(SITE_HIGH, w.base("high"));
        assert_eq!(w.l.installer.count(), 2);
    }
}

#[test]
fn an_image_is_flushed_before_it_runs_and_its_service_is_up_before_its_site_jumps_to_it() {
    let _g = clean();
    unsafe {
        let mut w = World::new();
        w.boot(0);
        for name in ["low", "high", "plain", "user"] {
            assert_flushed_before_init(&w, 0, w.record(name).unwrap());
        }
        for (name, site) in [("low", SITE), ("high", SITE_HIGH)] {
            let init = w.entry_of(0, false, w.record(name).unwrap());
            assert!(w.write_of(0, site) >= init, "{name}: hooked before `init`");
        }

        // a reload flushes the new image before its `init` too, and writes nothing in the firmware
        let (calls, entered) = (w.calls().len(), w.l.m.entered.len());
        let old = w.base("plain");
        assert_eq!(w.live(LIVE_RELOAD, PLAIN), OK);
        assert_ne!(w.base("plain"), old);
        assert!(
            w.l.m.live.iter().all(|b| b.0 != old),
            "the old block is free"
        );
        assert_eq!(w.entered(entered, false), ["plain"]);
        assert_flushed_before_init(&w, entered, w.record("plain").unwrap());
        assert!(w.calls()[calls..]
            .iter()
            .all(|c| matches!(c, PlatformCall::Flush { .. })));
    }
}

#[test]
fn every_write_of_the_firmware_is_masked_and_flushed() {
    let _g = clean();
    unsafe {
        let mut w = World::new();
        w.boot(0);
        assert_eq!(w.live(LIVE_UNLOAD, USER), OK);
        assert_eq!(w.live(LIVE_LOAD, USER), OK);
        let calls = w.calls();
        // the boot's two hooks, their restore and their second install
        let writes = calls
            .iter()
            .filter(|c| matches!(c, PlatformCall::Write { .. }))
            .count();
        assert_eq!(writes, 6);
        assert_masked_and_flushed(&calls);
    }
}

#[test]
fn an_unload_of_the_last_user_takes_the_services_down_and_a_load_brings_them_back() {
    let _g = clean();
    unsafe {
        let mut w = World::new();
        w.boot(0);
        let blocks = w.l.m.live.len();
        let recs = ["user", "high", "low"].map(|n| w.record(n).unwrap());
        let (calls, entered) = (w.calls().len(), w.l.m.entered.len());
        assert_eq!(w.live(LIVE_UNLOAD, USER), OK);
        // the users first, and a service's sites get the stock bytes back before its `fini`
        let fini: Vec<usize> = w.l.m.entered[entered..]
            .iter()
            .filter(|e| e.0)
            .map(|e| e.1)
            .collect();
        assert_eq!(fini, recs, "user, high, low");
        let at = recs.map(|r| w.entry_of(entered, true, r));
        assert!(w.write_of(calls, SITE_HIGH) < at[1], "high: `fini` first");
        assert!(w.write_of(calls, SITE) < at[2], "low: `fini` first");
        assert_eq!((w.site(SITE), w.site(SITE_HIGH)), (STOCK, STOCK));
        assert_eq!(w.l.installer.count(), 0);
        assert_eq!(w.loaded(), ["plain"]);
        assert!(w.l.m.live.len() < blocks, "the blocks are given back");

        let entered = w.l.m.entered.len();
        assert_eq!(w.live(LIVE_LOAD, USER), OK);
        assert_eq!(w.entered(entered, false), ["low", "high", "user"]);
        w.assert_hooked(SITE, w.base("low"));
        w.assert_hooked(SITE_HIGH, w.base("high"));
        assert_eq!(w.l.m.live.len(), blocks, "nothing is left over");
    }
}

#[test]
fn the_one_card_write_of_a_boot_is_the_selection_record_with_its_count() {
    let _g = clean();
    unsafe {
        let mut w = World::new();
        w.boot(0);
        {
            let writes = w.l.p.writes.borrow();
            let (own, boot) = writes.split_at(w.written);
            assert_eq!(boot.len(), 1, "one write");
            assert_eq!(boot[0].1, 512);
            assert_ne!(boot[0].0, own[0].0, "to the other copy");
        }
        match crate::selection::current_with(&w.l.p) {
            crate::selection::Choice::Use { record, .. } => assert_eq!(record.boot_counter, 1),
            _ => panic!("no selection record"),
        }
        assert_eq!(crate::card::info().claims, 0, "the card was ours already");
        let writes = w.l.p.writes.borrow().len();
        for op in [LIVE_RELOAD, LIVE_UNLOAD, LIVE_LOAD] {
            assert_eq!(w.live(op, USER), OK);
        }
        assert_eq!(
            w.l.p.writes.borrow().len(),
            writes,
            "the live job writes none"
        );
    }
}

#[test]
fn a_damaged_service_refuses_its_users_only_and_leaves_no_hook_and_no_block() {
    let _g = clean();
    unsafe {
        let mut w = World::new();
        w.l.m
            .files
            .get_mut(b"services/high.dks".as_slice())
            .unwrap()[0] ^= 0xff;
        w.boot(0);
        assert_eq!(w.entered(0, false).last().unwrap(), "plain");
        assert!(!w.entered(0, false).contains(&"user".into()));
        assert_eq!(w.loaded(), ["plain"], "no service stays up for nobody");
        assert_ne!(crate::boot::rows().results[USER_AT], OK);
        assert_eq!(crate::boot::rows().results[PLAIN_AT], OK);
        assert_eq!((w.site(SITE), w.site(SITE_HIGH)), (STOCK, STOCK));
        assert_masked_and_flushed(&w.calls());
        // `plain` and the port file
        assert_eq!(w.l.m.live.len(), 2);
    }
}

#[test]
fn a_reload_of_a_damaged_file_changes_nothing() {
    let _g = clean();
    unsafe {
        let mut w = World::new();
        w.boot(0);
        w.l.m.files.get_mut(&PLAIN[..PLAIN.len() - 1]).unwrap()[0] ^= 0xff;
        let before = (w.calls().len(), w.l.m.entered.len(), w.base("plain"));
        assert_ne!(w.live(LIVE_RELOAD, PLAIN), OK);
        assert_eq!(
            (w.calls().len(), w.l.m.entered.len(), w.base("plain")),
            before
        );
    }
}

#[test]
fn a_safe_boot_runs_nothing_and_writes_no_firmware() {
    let _g = clean();
    unsafe {
        let mut w = World::new();
        w.boot(dkrt_sdk::sel::FLAG_SAFE_ONCE);
        assert_eq!(crate::boot::info().safe, 1);
        assert_eq!(w.l.m.entered, []);
        assert_eq!(w.calls(), []);
        assert_eq!((w.site(SITE), w.site(SITE_HIGH)), (STOCK, STOCK));
    }
}
