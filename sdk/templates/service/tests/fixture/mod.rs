//! What `__NAME__` gives the shared suite: two small modules, one that is refused, and what the service holds.
use dkrt_abi::provider::query_list::Q_LIST;
use dkrt_abi::provider::Query;
use dkrt_sdk::records::KIND___UPPER___ITEM as ITEM;
use dkrt_service_suite::{
    key_module, subject, Changed, FakeCore, HeldPool, Modules, ServiceFixture, Work,
};
use dkrt_svc___NAME__::__CAMEL__;

// the service file's source: its `service!` call is the one place that lists the parts
dkrt_service_suite::service_file!();

pub struct __CAMEL__Fixture;

impl ServiceFixture for __CAMEL__Fixture {
    type Service = __CAMEL__;
    /// Work that goes on after a call (a load, a save). A service that starts some says `Work::Outlives` with how a test starts it, and its `can_stop` answers
    /// busy until the work has ended.
    const WORK: Work = Work::Nothing("an item is claimed and released within its call");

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

    /// The owner keeps the limit itself (`ITEMS`), so the suite compares it with `module.toml`: one module takes the whole pool, another takes it
    /// after the first has left, one takes one item more.
    fn pools_held_by_the_service() -> Vec<HeldPool> {
        vec![HeldPool {
            pool: "items",
            full: key_module!(0, ITEM, [0x41, 0x42, 0x43, 0x44]),
            again: key_module!(1, ITEM, [0x61, 0x62, 0x63, 0x64]),
            over: key_module!(0, ITEM, [0x51, 0x52, 0x53, 0x54, 0x55]),
        }]
    }
}
