//! What `sequencer` gives the shared suite: example modules that open the service, skip tracks and shape other tracks, and what the service holds. Their `init` calls the owner's verbs, as the
//! service file's exports do. The service owns no record kind and no pool.
//!
//! The file's owner is built for one device and refuses to start on another, so the suite's service is [`ByDevice`]: the owner the file would have for the device of the run.
use core::mem::MaybeUninit;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::profiles::{DN2, DT2, ST};
use dkrt_abi::provider::{Consumer, ConsumerId, Declarations, Provider, Status, Ticker};
use dkrt_abi::service::SettleCtx;
use dkrt_abi::site_frame::FRAME_BYTES;
use dkrt_sdk::{E_REG_DEVICE, OK};
use dkrt_service_suite::Work;
use dkrt_service_suite::{
    core_imports, subject, Changed, Dsp, FakeCore, Hooks, Init, KeysCopy, Module, Modules,
    ServiceFixture,
};
use dkrt_svc_sequencer::{Sequencer, TrigStateHome, MASK_BITS, MASK_BYTES};
use std::sync::atomic::Ordering;

#[cfg(not(feature = "as-service-file"))]
compile_error!("the service file is compiled into this test with the `as-service-file` feature on: without it the file's own unit tests join this binary and share its statics (they run once, in the file's own workspace)");

// the service file's source: its `service!` call is the one place that lists the parts
dkrt_service_suite::service_file!();

use file::device_profile::PROFILE;
use file::firmware::passes::FirmwarePasses;
use file::firmware::pattern::FirmwarePattern;

/// The file's owner as it is built for the device `DEVICE`.
type Owned<const DEVICE: u32> = Sequencer<FirmwarePasses, DEVICE>;

pub enum ByDevice {
    Dt2(Owned<{ DT2.id }>),
    Dn2(Owned<{ DN2.id }>),
    St(Owned<{ ST.id }>),
}

/// The same call on the owner of whichever device.
macro_rules! owner {
    ($on:expr, $o:ident => $call:expr) => {
        match $on {
            ByDevice::Dt2($o) => $call,
            ByDevice::Dn2($o) => $call,
            ByDevice::St($o) => $call,
        }
    };
}

/// Start the owner for one device where it lives.
fn start<const DEVICE: u32>(core: &FakeCore) -> Result<Owned<DEVICE>, Status> {
    let mut slot = MaybeUninit::uninit();
    Owned::<DEVICE>::start_in(core, &mut slot)?;
    // SAFETY: start_in wrote it; the owner holds no pointer into itself
    Ok(unsafe { slot.assume_init() })
}

impl Provider<FakeCore> for ByDevice {
    fn declare(&self, d: &mut Declarations) {
        owner!(self, o => Provider::<FakeCore>::declare(o, d))
    }
    fn start_in(core: &FakeCore, slot: &mut MaybeUninit<ByDevice>) -> Result<(), Status> {
        slot.write(match core.device_id() {
            d if d == DT2.id => ByDevice::Dt2(start(core)?),
            d if d == DN2.id => ByDevice::Dn2(start(core)?),
            d if d == ST.id => ByDevice::St(start(core)?),
            _ => return Err(E_REG_DEVICE),
        });
        Ok(())
    }
    fn attach(&mut self, core: &FakeCore, c: &Consumer<'_>) -> Result<(), Status> {
        owner!(self, o => o.attach(core, c))
    }
    fn detach(&mut self, core: &FakeCore, c: ConsumerId) {
        owner!(self, o => o.detach(core, c))
    }
    fn can_stop(&self, core: &FakeCore) -> Result<(), Status> {
        owner!(self, o => o.can_stop(core))
    }
    fn stop(&mut self, core: &FakeCore) {
        owner!(self, o => o.stop(core))
    }
    fn settle(&mut self, core: &FakeCore, s: &SettleCtx) {
        owner!(self, o => o.settle(core, s))
    }
    fn reload_done(&mut self, core: &FakeCore) {
        owner!(self, o => o.reload_done(core))
    }
}

impl Ticker<FakeCore> for ByDevice {
    fn tick(&mut self, core: &FakeCore, phase: u32) {
        owner!(self, o => o.tick(core, phase))
    }
    fn pre_tick(core: &FakeCore, phase: u32) {
        // no owner is entered here: the pass clock works on the file's state, whichever device
        <Owned<{ PROFILE.id }> as Ticker<FakeCore>>::pre_tick(core, phase)
    }
}

/// A module's `init`: open the service, skip the tracks of `skip`, own track `shaped` and rest its step `rested` in the first pass.
fn claim(init: &mut Init, skip: u32, shaped: u32, rested: u32) {
    let me = init.rec as u8 + 1;
    let core = init.core;
    let mut mask = [0xff; MASK_BYTES];
    mask[rested as usize / 8] &= !(1 << (rested % 8));
    subject::<ByDevice, _>(|s| {
        owner!(s, o => {
            o.open(me).expect("open");
            o.skip_tracks(core, me, skip).expect("skip");
            o.shape_claim(core, me, 1 << shaped).expect("claim");
            o.shape_mask::<_, FirmwarePattern>(core, me, shaped, 0, mask)
                .expect("mask");
        })
    });
}

/// The tracks module `a` skips, the track it shapes and the step it rests.
pub const A_SKIPS: u32 = 0b0101;
pub const A_SHAPES: u32 = 4;
pub const A_RESTS: u32 = 1;

fn a(init: &mut Init) {
    claim(init, A_SKIPS, A_SHAPES, A_RESTS);
}
fn b(init: &mut Init) {
    claim(init, 0b0010, 5, 2);
}
/// The keys of `a` with other tracks and another step.
fn a_changed(init: &mut Init) {
    claim(init, 0b1000, 6, 3);
}
/// Claims as a module does, then writes a record of a kind no service owns: the commit refuses it, and the claims must go with it.
fn refused(init: &mut Init) {
    claim(init, 0b1_0000_0000, 7, 0);
    init.record(0x7fff, &[0; 8]);
}

fn module(sel: u32, init: fn(&mut Init)) -> Module {
    Module {
        sel,
        keys: KeysCopy::empty,
        groups: &[],
        init,
        dsp: Dsp::default(),
    }
}

pub struct SequencerFixture;

impl ServiceFixture for SequencerFixture {
    type Service = ByDevice;
    const WORK: Work =
        Work::Nothing("it starts no load or save: trig state is written in the hook or the pass");

    fn modules() -> Modules {
        Modules {
            a: module(0, a),
            a_changed: Changed::Module(module(0, a_changed)),
            b: module(1, b),
            refused: module(2, refused),
        }
    }

    /// For each track: whether the interrupt skips it, who owns it, and which of its first 16 steps the first pass rests.
    fn state(core: &FakeCore) -> Vec<u32> {
        let state = FirmwarePasses::trig_state();
        (0..MASK_BITS)
            .flat_map(|t| {
                let silenced = !state.silence().admits(core, t);
                // 0xff: a track the device lacks
                let owner = subject::<ByDevice, _>(|s| owner!(s, o => o.track_owner(core, t)))
                    .map_or(0xff, u32::from);
                let rested = (0..16)
                    .filter(|&s| !state.masks().admits(core, t, s, 0))
                    .fold(0, |all, s| all | 1 << s);
                [silenced as u32, owner, rested]
            })
            .collect()
    }

    fn salt_same() -> &'static [(&'static str, &'static str)] {
        &[
            (
                "memory",
                "the claims are the service's own state, shown by the state view; no firmware word",
            ),
            ("dsp", "a claim has no DSP section"),
            ("settings", "a load writes no setting"),
        ]
    }

    /// Both relay hooks run on the host, over the file's build (the frame of a call on track 0, and of a plain trig's LED write).
    fn hooks(h: &mut Hooks) {
        // the file's start and hooks ask the core import for the device
        core_imports::DEVICE.store(PROFILE.id, Ordering::SeqCst);
        h.fire("cf.sequencer.hook.isr_build_trig_call", || {
            let mut frame = [0u32; FRAME_BYTES / 4 + 8];
            // SAFETY: the buffer is a builder frame
            assert_eq!(
                unsafe { file::hooks::isr_build_trig_call(frame.as_mut_ptr(), 0) },
                dkrt_abi::site_frame::CONTINUE
            );
        })
        .fire("cf.sequencer.hook.grid_trig_led", || {
            let mut frame = [0u32; FRAME_BYTES / 4 + 3];
            // SAFETY: the buffer is the frame of an LED write, with the loop's two stack words
            unsafe { file::hooks::grid_trig_led(frame.as_mut_ptr(), OK as u32) };
        });
    }
}
