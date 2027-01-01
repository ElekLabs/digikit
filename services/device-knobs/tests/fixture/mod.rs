//! What `device-knobs` gives the shared suite. A module gives the service nothing when it loads: it asks for a knob when it needs one. The service keeps nothing for a
//! consumer and no work of it outlives a call.
use core::mem::MaybeUninit;
use dkrt_abi::provider::{DeviceKnobStore, Provider, Status};
use dkrt_service_suite::{
    subject, Changed, Dsp, FakeCore, Init, KeysCopy, Module, Modules, ServiceFixture, Work,
};

// the service file's source: its `service!` call is the one place that lists the parts
dkrt_service_suite::service_file!();

/// The file's owner, as a type of this crate for the suite's `subject`.
pub struct Knobs(file::Owner);

impl Provider<FakeCore> for Knobs {
    fn start_in(core: &FakeCore, slot: &mut MaybeUninit<Knobs>) -> Result<(), Status> {
        let mut made = MaybeUninit::uninit();
        file::Owner::start_in(core, &mut made)?;
        // SAFETY: start_in wrote it
        slot.write(Knobs(unsafe { made.assume_init() }));
        Ok(())
    }
}

pub struct KnobsFixture;

fn module(sel: u32, init: fn(&mut Init)) -> Module {
    Module {
        sel,
        keys: KeysCopy::empty,
        groups: &[],
        init,
        dsp: Dsp::default(),
    }
}

fn nothing(_: &mut Init) {}

/// A record of a kind no service owns: the commit refuses it.
fn stray_record(init: &mut Init) {
    init.record(0x7fff, &[0; 8]);
}

impl ServiceFixture for KnobsFixture {
    type Service = Knobs;

    const WORK: Work = Work::Nothing("the service only reads the firmware's tables");

    fn modules() -> Modules {
        Modules {
            a: module(0, nothing),
            a_changed: Changed::Nothing(
                "a load gives the service nothing: a knob is named by the device",
            ),
            b: module(1, nothing),
            refused: module(2, stray_record),
        }
    }

    /// The knobs it lists: none without the parameter table of an image.
    fn state(core: &FakeCore) -> Vec<u32> {
        subject::<Knobs, _>(|k| DeviceKnobStore::next(&mut k.0, core, None))
            .ok()
            .into_iter()
            .collect()
    }
}
