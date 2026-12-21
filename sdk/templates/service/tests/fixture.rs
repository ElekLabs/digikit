//! What `__NAME__` gives the shared suite: four modules of one item each, and what the service holds.
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::provider::ProviderRow;
use dkrt_service_suite::{Modules, ServiceFixture};
use dkrt_sdk::records::KIND___UPPER___ITEM;
use dkrt_svc___NAME__::__CAMEL__;
use dkrt_test_support::contract::{Dsp, Init, Module};
use dkrt_test_support::{subject, FakeCore};

// the core imports (`dkc_*`) of the service file, as host functions (this test links no runtime)
#[path = "../../../runtime/core/test-support/stubs/core_imports.rs"]
mod stubs;

// the service file's source: its `service!` call is the one place that lists the parts
#[path = "../dks/src/lib.rs"]
mod file;

pub struct __CAMEL__Fixture;

/// The key of each module's item (`DK_KEY_<ID>`: not 0).
const A: u32 = 0x11;
const B: u32 = 0x22;
/// More items than the service holds (its pool has 4): it refuses the module when it applies them.
const TOO_MANY: [u32; 5] = [0x31, 0x32, 0x33, 0x34, 0x35];

fn item(init: &mut Init, key: u32) {
    init.record(KIND___UPPER___ITEM, &key.to_be_bytes());
}

fn module(sel: u32, keys: &'static [u32], init: fn(&mut Init)) -> Module {
    // the keys of the items the header table lists for the module, as a group of its kind
    let groups: &'static [(u32, &'static [u32])] = Box::leak(Box::new([(KIND___UPPER___ITEM, keys)]));
    Module {
        sel,
        keys: KeysCopy::empty,
        groups,
        init,
        dsp: Dsp::default(),
    }
}

impl ServiceFixture for __CAMEL__Fixture {
    type Service = __CAMEL__;

    fn row() -> &'static ProviderRow {
        file::dk_svc_row()
    }

    fn modules() -> Modules {
        Modules {
            a: module(0, &[A], |i| item(i, A)),
            a_changed: module(0, &[A], |i| item(i, A)),
            b: module(1, &[B], |i| item(i, B)),
            refused: module(2, &TOO_MANY, |i| TOO_MANY.iter().for_each(|k| item(i, *k))),
        }
    }

    /// The items held and the key of the item each of the first two modules (consumers 1 and 2) holds.
    fn state(_core: &FakeCore) -> Vec<u32> {
        subject::<__CAMEL__, _>(|s| vec![s.held() as u32, s.key_of(1).unwrap_or(0), s.key_of(2).unwrap_or(0)])
    }

    /// An item is its key and nothing else: a module with the same key cannot differ in any area.
    fn stateless() -> bool {
        true
    }

    fn salt_same() -> &'static [(&'static str, &'static str)] {
        const WHY: &str = "an item is its key: a module with the same key has the same content";
        &[("memory", WHY), ("dsp", WHY), ("settings", WHY), ("state", WHY)]
    }
}
