//! What `local-count` gives the shared suite: four modules of items, and what the service holds.
use dkrt_abi::provider::ProviderRow;
use dkrt_fixture_local_count::LocalCount;
use dkrt_sdk::records::KIND_LOCAL_COUNT_ITEM as ITEM;
use dkrt_service_suite::{key_module, subject, FakeCore, Modules, ServiceFixture};

// the service file's source: its `service!` call is the one place that lists the parts
#[path = "../dks/src/lib.rs"]
mod file;

pub struct LocalCountFixture;

impl ServiceFixture for LocalCountFixture {
    type Service = LocalCount;

    fn row() -> &'static ProviderRow {
        file::dk_svc_row()
    }

    /// An item is its key, so no module can differ from another of the same key (`a_changed: None`). `refused` holds more items than the service's pool of 4.
    fn modules() -> Modules {
        Modules {
            a: key_module!(0, ITEM, [0x11]),
            a_changed: None,
            b: key_module!(1, ITEM, [0x22]),
            refused: key_module!(2, ITEM, [0x31, 0x32, 0x33, 0x34, 0x35]),
        }
    }

    /// The items held, and the key of the item each of the first two modules (consumers 1 and 2) holds.
    fn state(_: &FakeCore) -> Vec<u32> {
        subject::<LocalCount, _>(|s| {
            vec![
                s.held() as u32,
                s.key_of(1).unwrap_or(0),
                s.key_of(2).unwrap_or(0),
            ]
        })
    }
}
