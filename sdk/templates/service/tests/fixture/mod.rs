//! What `__NAME__` gives the shared suite: two small modules, one that is refused, and what the service holds.
use dkrt_abi::provider::query_list::Q_LIST;
use dkrt_abi::provider::Query;
use dkrt_sdk::records::KIND___UPPER___ITEM as ITEM;
use dkrt_service_suite::{key_module, subject, Changed, FakeCore, Modules, ServiceFixture};
use dkrt_svc___NAME__::__CAMEL__;

// the service file's source: its `service!` call is the one place that lists the parts
dkrt_service_suite::service_file!();

pub struct __CAMEL__Fixture;

impl ServiceFixture for __CAMEL__Fixture {
    type Service = __CAMEL__;

    /// An item is its key, so no module can differ from another of the same key (`Changed::Nothing`). `refused` holds more items than the pool has.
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

    /// What the service's own list query answers for every kind, from the first item.
    fn state(core: &FakeCore) -> Vec<u32> {
        let mut reply = [0u8; 256];
        let len = subject::<__CAMEL__, _>(|s| s.query(core, Q_LIST, &[0; 4], &mut reply))
            .expect("the list of the held items");
        reply[..len].iter().map(|&b| u32::from(b)).collect()
    }

    /// The records of a module claim the pool (`claims` in `module.toml`), so the package manager judges it at load.
    fn pools_judged_elsewhere() -> &'static [(&'static str, &'static str)] {
        &[(
            "items",
            "its records claim it and the package manager judges it at load; the service takes no unit at run time",
        )]
    }
}
