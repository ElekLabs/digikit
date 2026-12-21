//! What `local-count` gives the shared suite: four modules of items, and what the service holds.
use dkrt_abi::provider::ProviderRow;
use dkrt_fixture_local_count::LocalCount;
use dkrt_sdk::records::KIND_LOCAL_COUNT_ITEM as ITEM;
use dkrt_service_suite::{key_module, subject, Changed, FakeCore, Modules, ServiceFixture};

// the service file's source: its `service!` call is the one place that lists the parts
#[path = "../dks/src/lib.rs"]
mod file;

pub struct LocalCountFixture;

impl ServiceFixture for LocalCountFixture {
    type Service = LocalCount;

    fn row() -> &'static ProviderRow {
        file::dk_svc_row()
    }

    /// An item is its key, so no module can differ from another of the same key (`Changed::Nothing`). `refused` holds more items than the service's pool of 4.
    fn modules() -> Modules {
        Modules {
            a: key_module!(0, ITEM, [0x11]),
            a_changed: Changed::Nothing(
                "an item is its key: no module differs from another of the same key",
            ),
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

    /// The pool `counts` is claimed by the records of its modules (`claims` in `module.toml`): the package manager judges it when a module loads, from the numbers of the manifest.
    /// The service takes no unit of it at run time (`pool_claim`).
    fn pools_judged_elsewhere() -> &'static [(&'static str, &'static str)] {
        &[(
            "counts",
            "its records claim it and the package manager judges it at load; the service takes no unit at run time",
        )]
    }
}
