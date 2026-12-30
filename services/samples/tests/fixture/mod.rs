//! What `samples` gives the shared suite: example modules and what the service holds for them. The service owns no record kind and no pool.
//!
//! What a module brings depends on the device. With a SHARC DSP it is the track-table record of its DSP section (version 5), as the sample-playback machine under
//! `modules/machines` has for its `sample_records`, with local ids 1 and 2. With a peer core there is no such section: the module opens a sample pool in its `init` and
//! asks for a file, over a made-up SampleStore. So the suite's service is [`ByDevice`]. The module that must be refused makes a record of a kind no service owns, which
//! the loader refuses at the commit after the rows were claimed, so the suite exercises the release.
use core::mem::MaybeUninit;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::{DspSec, Job};
use dkrt_abi::dsp_kind::DspKind;
use dkrt_abi::provider::{Consumer, ConsumerId, DspPart, Provider, Status, Ticker};
use dkrt_abi::service::Claim;
use dkrt_service_suite::Work;
use dkrt_service_suite::{
    subject, Changed, Dsp, FakeCore, Init, KeysCopy, Module, Modules, ServiceFixture,
};
use dkrt_svc_samples::peak_windows::job_link::JobFile;
use dkrt_svc_samples::pool::table::{self, PoolTable, POOL_TABLE};

// the service file's source: its `service!` call is the one place that lists the parts
dkrt_service_suite::service_file!();

#[path = "../support/store.rs"]
mod store;

use file::exports::File;
use file::Owner;

/// The file's owner over the backing of the device of the run.
pub struct ByDevice {
    samples: Owner,
    peer: bool,
}

impl Provider<FakeCore> for ByDevice {
    fn start_in(core: &FakeCore, slot: &mut MaybeUninit<ByDevice>) -> Result<(), Status> {
        let peer = DspKind::of(core.device_id()) == DspKind::Peer;
        let samples = if peer {
            let (sample_store, reader) = store::store();
            PoolTable::reset(&POOL_TABLE, core, true);
            Owner::on_store(sample_store, reader, &POOL_TABLE, File::job_link())
        } else {
            let mut made = MaybeUninit::uninit();
            Owner::start_in(core, &mut made)?;
            // SAFETY: start_in wrote it
            unsafe { made.assume_init() }
        };
        slot.write(ByDevice { samples, peer });
        Ok(())
    }
    fn attach(&mut self, core: &FakeCore, c: &Consumer<'_>) -> Result<(), Status> {
        self.samples.attach(core, c)
    }
    fn detach(&mut self, core: &FakeCore, c: ConsumerId) {
        self.samples.detach(core, c)
    }
    fn can_stop(&self, core: &FakeCore) -> Result<(), Status> {
        Provider::can_stop(&self.samples, core)
    }
    fn can_detach(&self, core: &FakeCore) -> Result<(), Status> {
        Provider::can_detach(&self.samples, core)
    }
}

/// A peer device has no DSP section, so the loader hands the service none there.
impl DspPart<FakeCore> for ByDevice {
    fn check_sections(
        &mut self,
        core: &FakeCore,
        sec: &DspSec,
        job: &mut Job,
    ) -> Result<(), Status> {
        self.samples.check_sections(core, sec, job)
    }
    fn admit(&mut self, core: &FakeCore, job: &Job) -> Result<(), Status> {
        if self.peer {
            return Ok(());
        }
        self.samples.admit(core, job)
    }
    fn claim(&mut self, core: &FakeCore, c: &mut Claim) {
        if !self.peer {
            self.samples.claim(core, c)
        }
    }
    fn release(&mut self, core: &FakeCore, module: usize) {
        DspPart::release(&mut self.samples, core, module)
    }
    fn loaded(&mut self, core: &FakeCore, module: usize) {
        self.samples.loaded(core, module)
    }
}

impl Ticker<FakeCore> for ByDevice {
    fn tick(&mut self, core: &FakeCore, phase: u32) {
        Ticker::tick(&mut self.samples, core, phase)
    }
    fn pre_tick(core: &FakeCore, phase: u32) {
        <Owner as Ticker<FakeCore>>::pre_tick(core, phase)
    }
}

/// A module's `init` on a peer device: open its pool and ask for the file `path`.
fn open_pool(init: &mut Init, path: &core::ffi::CStr) {
    let core = init.core;
    if DspKind::of(core.device_id()) != DspKind::Peer {
        return;
    }
    core.source.set(init.rec as u8 + 1);
    let handle = subject::<ByDevice, _>(|s| s.samples.open_first(core));
    assert!(handle > 0, "open: {handle}");
    // SAFETY: a NUL-terminated path
    let index = unsafe { table::pool_add(&POOL_TABLE, core, handle as u32, path.as_ptr().cast()) };
    assert!(index >= 0, "add: {index}");
    core.source.set(0);
}

fn a(init: &mut Init) {
    open_pool(init, c"SND/A");
}
/// The keys of `a` and another file.
fn a_changed(init: &mut Init) {
    open_pool(init, c"SND/C");
}
fn b(init: &mut Init) {
    open_pool(init, c"SND/B");
}

/// A record of a kind that no service owns: `dk_record_add` refuses it (`E_FORMAT`), and the commit reports the refusal.
fn stray_record(init: &mut Init) {
    open_pool(init, c"SND/BAD");
    init.record(0x7fff, &[0; 8]);
}

fn module(sel: u32, local: u32, init: fn(&mut Init)) -> Module {
    Module {
        sel,
        keys: KeysCopy::empty,
        groups: &[],
        init,
        dsp: Dsp {
            bank: Some(local),
            ..Dsp::default()
        },
    }
}

pub struct SamplesFixture;

/// Module `a` selects a file of many chunks and one pass of the service starts its load. Only over a store can a host start one.
fn start_load(core: &FakeCore) -> Result<(), &'static str> {
    if DspKind::of(core.device_id()) != DspKind::Peer {
        return Err("the card backing finds its adapter in a table of 32-bit addresses, which a host cannot fill; samples::tests::the_service_stays_while_the_adapter_may_still_write_and_is_usable_after covers it");
    }
    store::add_file("SND/A", &std::vec![0; 1 << 20]);
    core.source.set(1);
    let handle = subject::<ByDevice, _>(|s| s.samples.open_first(core));
    // SAFETY: a NUL-terminated path
    let set = unsafe {
        table::pool_set(
            &POOL_TABLE,
            core,
            handle as u32,
            0,
            c"SND/A".as_ptr().cast(),
        )
    };
    assert!(set >= 0, "set: {set}");
    core.source.set(0);
    subject::<ByDevice, _>(|s| Ticker::tick(s, core, dkrt_abi::service::tick_phase::EARLY));
    Ok(())
}

impl ServiceFixture for SamplesFixture {
    type Service = ByDevice;
    const WORK: Work = Work::Outlives(start_load);

    fn modules() -> Modules {
        Modules {
            a: module(0, 1, a),
            // the keys of `a`, another local id and another file
            a_changed: Changed::Module(module(0, 3, a_changed)),
            b: module(1, 2, b),
            refused: module(2, 1, stray_record),
        }
    }

    /// Which module records hold a track table, the handle each local id of a record has, and the paths of the first entry of each pool.
    fn state(core: &FakeCore) -> Vec<u32> {
        subject::<ByDevice, _>(|s| {
            let mut v = Vec::new();
            for rec in 0..4 {
                v.push(s.samples.has_table(rec) as u32);
                core.source.set(rec as u8 + 1);
                for local in 1..=3 {
                    v.push(s.samples.tracks(core, local) as u32);
                }
                let mut path = [0u8; 16];
                // SAFETY: the buffer holds its 16 bytes
                let got = unsafe {
                    table::pool_path(&POOL_TABLE, core, rec as u32 + 1, 0, path.as_mut_ptr(), 16)
                };
                v.push(got as u32);
                v.extend(path.map(u32::from));
            }
            core.source.set(0);
            v
        })
    }

    fn pools_judged_elsewhere() -> &'static [(&'static str, &'static str)] {
        &[(
            "clients",
            "the package manager judges it at load from the claim in the file's header; the service's own client slots (dsp.rs) guard a file with no claim",
        )]
    }

    fn salt_same() -> &'static [(&'static str, &'static str)] {
        &[
            (
                "memory",
                "the track table is the service's own state, shown by the state view; no firmware word",
            ),
            ("dsp", "a track-table record changes no DSP state"),
            ("settings", "a load writes no setting"),
        ]
    }
}
