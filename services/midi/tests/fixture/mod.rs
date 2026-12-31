//! What `midi` gives the shared suite. A module gives the service nothing when it loads: a mapping names a knob by the module's and the parameter's ids, and the service
//! asks for its code when it needs it. So the example modules call no builder, and the service keeps nothing for a consumer. Its work that outlives a call is a call of
//! the MIDI task into the firmware.
use core::cell::Cell;
use core::mem::MaybeUninit;
use dkrt_abi::provider::{name_hash, Provider, Status, Step, Ticker};
use dkrt_service_suite::{
    subject, Changed, Dsp, FakeCore, Init, KeysCopy, Module, Modules, ServiceFixture, Work,
};
use dkrt_svc_midi::{Mapping, Row};
use dkrt_test_support::{Readers, TableDesc};

// the service file's source: its `service!` call is the one place that lists the parts
dkrt_service_suite::service_file!();

/// The UI passes after which the MIDI task's call has returned.
const PASSES_IN_FLIGHT: u32 = 3;

/// The file's owner, with the MIDI task of the test: it leaves the firmware after some UI passes.
pub struct Driven {
    midi: file::Owner,
    in_flight: Cell<u32>,
}

impl Provider<FakeCore> for Driven {
    fn start_in(core: &FakeCore, slot: &mut MaybeUninit<Driven>) -> Result<(), Status> {
        let mut made = MaybeUninit::uninit();
        file::Owner::start_in(core, &mut made)?;
        // SAFETY: start_in wrote it
        let midi = unsafe { made.assume_init() };
        slot.write(Driven {
            midi,
            in_flight: Cell::new(0),
        });
        Ok(())
    }
    fn can_stop(&self, core: &FakeCore) -> Result<(), Status> {
        Provider::can_stop(&self.midi, core)
    }
    fn let_go(&mut self, core: &FakeCore) -> Step {
        Provider::let_go(&mut self.midi, core)
    }
}

impl Ticker<FakeCore> for Driven {
    fn tick(&mut self, core: &FakeCore, phase: u32) {
        Ticker::tick(&mut self.midi, core, phase);
        let left = self.in_flight.get();
        if left > 0 {
            self.in_flight.set(left - 1);
            if left == 1 {
                file::firmware::CALLS.end();
            }
        }
    }
}

/// The MIDI task goes into the firmware for a mapped message.
fn enter_the_firmware(_: &FakeCore) -> Result<(), &'static str> {
    file::firmware::CALLS.begin();
    subject::<Driven, _>(|d| d.in_flight.set(PASSES_IN_FLIGHT));
    Ok(())
}

pub struct MidiFixture;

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

impl ServiceFixture for MidiFixture {
    type Service = Driven;

    const WORK: Work = Work::Outlives(enter_the_firmware);

    /// The shared table `key_subscribers` of `core/input` (one column of routine pointers): the service takes a row of it when it starts.
    fn image(core: &mut FakeCore) {
        let name = name_hash("key_subscribers");
        let table = TableDesc::new(name, 16, 0, Readers::UI, 1, 0, &[4]).expect("the table");
        core.set_tables(&[table], 0);
    }

    fn modules() -> Modules {
        Modules {
            a: module(0, nothing),
            a_changed: Changed::Nothing(
                "a load gives the service nothing: a mapping names a module's knob by ids",
            ),
            b: module(1, nothing),
            refused: module(2, stray_record),
        }
    }

    /// The mappings and which of them are live.
    fn state(core: &FakeCore) -> Vec<u32> {
        let none = Row {
            mapping: Mapping::NONE,
            slot: 0,
            state: 0,
            reserved: 0,
        };
        let mut out = [none; 64];
        let count = subject::<Driven, _>(|d| d.midi.list(core, 0, &mut out)).expect("the list");
        out[..count as usize]
            .iter()
            .map(|r| u32::from_be_bytes([r.slot, r.state, r.mapping.source, r.mapping.target]))
            .collect()
    }
}
