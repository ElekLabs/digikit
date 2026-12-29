//! What `sampler` gives the shared suite. The service has no consumers, no record kind and no pool: a module's load changes nothing of
//! it, so the two modules do nothing and the refused one makes a record that no service owns. Its owner is the file's own: with no
//! run it reads and writes no register.
use dkrt_service_suite::{subject, Changed, FakeCore, Init, Module, Modules, ServiceFixture, Work};

// the service file's source: its `service!` call is the one place that lists the parts
dkrt_service_suite::service_file!();

pub struct SamplerFixture;

fn nothing(_: &mut Init) {}

/// Refused at the commit: a record of a kind no service owns.
fn stray_record(i: &mut Init) {
    i.record(0x7fff, &[0; 8]);
}

impl ServiceFixture for SamplerFixture {
    type Service = crate::Owner;
    const WORK: Work = Work::Nothing("a run belongs to no module, and its stop ends it at once");

    fn modules() -> Modules {
        Modules {
            a: Module::new(0, &[], nothing),
            a_changed: Changed::Nothing("no module puts anything into the service"),
            b: Module::new(1, &[], nothing),
            refused: Module::new(2, &[], stray_record),
        }
    }

    fn state(_: &FakeCore) -> Vec<u32> {
        subject::<crate::Owner, _>(|s| vec![s.status() as u32])
    }
}
