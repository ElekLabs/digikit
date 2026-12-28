//! What `shortcuts` gives the shared suite. A module gives the service nothing when it loads: it declares its actions and keys in const tables, which the runtime core reads and
//! the service asks for when the core's revision moves (`tests/derived_table.rs`). So the example modules call no builder, and the service keeps nothing for a consumer.
use dkrt_service_suite::{
    subject, Changed, Dsp, FakeCore, Init, KeysCopy, Module, Modules, ServiceFixture, Work,
};

#[path = "../support/mod.rs"]
mod support;

// the service file's source: its `service!` call is the one place that lists the parts
dkrt_service_suite::service_file!();

pub struct ShortcutsFixture;

fn module(sel: u32, init: fn(&mut Init)) -> Module {
    Module {
        sel,
        keys: KeysCopy::empty,
        groups: &[],
        init,
        dsp: Dsp::default(),
    }
}

fn nothing(_init: &mut Init) {}

/// A record of a kind no service owns: the commit refuses it.
fn stray_record(init: &mut Init) {
    init.record(0x7fff, &[0; 8]);
}

impl ServiceFixture for ShortcutsFixture {
    /// The owner over the support's fake routine, so that the row of the table holds a fixed word. That the file's owner holds `dk_shortcuts_key` is `tests/file.rs`.
    type Service = support::Owner;

    const WORK: Work = Work::Nothing(
        "it starts no load or save: a binding change is stored by the core in the call",
    );

    fn modules() -> Modules {
        Modules {
            a: module(0, nothing),
            a_changed: Changed::Nothing(
                "a load gives the service nothing: the core lists what the modules declare",
            ),
            b: module(1, nothing),
            refused: module(2, stray_record),
        }
    }

    /// How many bindings the service's table holds.
    fn state(_core: &FakeCore) -> Vec<u32> {
        subject::<support::Owner, _>(|s| vec![s.bindings().count() as u32])
    }

    /// The shared table `key_subscribers`: the service takes a row of it when it starts.
    fn image(core: &mut FakeCore) {
        core.set_tables(&[support::table()], 0);
    }
}
