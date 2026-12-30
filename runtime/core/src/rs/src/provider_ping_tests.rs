//! The provider contract over the fixture `local-ping` (an owner object with the lifecycle, tick and query parts) on `FakeCore`: the shared suite (`provider_contract`) on every
//! profile, and what only this fixture shows, through the part tables of its row as the runtime calls them: the counters of attach and detach per consumer, the tick, the
//! query and the stop.
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::profiles::ALL;
use dkrt_abi::provider::{Consumer, ConsumerId, Provider};
use dkrt_fixture_local_ping::{
    LocalPing, COUNTERS_LEN, OP_ADVANCE, OP_COUNT, OP_COUNTERS, STATE_VERSION,
};
use dkrt_sdk::{E_NOT_FOUND, E_TOO_BIG};
use dkrt_test_support::contract::Work;
use dkrt_test_support::contract::{Dsp, Fixture, Init, Module, Rows};
use dkrt_test_support::{provider_contract, Driver, FakeCore, ProviderDriver, Recipe, RowBuilder};

/// The parts the file adopts (`service!(LocalPing, "local-ping", &[], parts = [Tick, Query, Command, State], ...)`).
struct PingRecipe;

impl Recipe for PingRecipe {
    type P = LocalPing;
    const WORK: Work = Work::Nothing("a test service: no load or save");
    const NAME: &'static str = "local-ping";
    fn parts(b: RowBuilder<LocalPing>) -> RowBuilder<LocalPing> {
        b.tick().query().command().state()
    }
    fn change_state(p: &mut LocalPing) -> bool {
        // a consumer attaches: the count is the state the part carries
        // SAFETY: a null section is a module with no records
        let consumer = unsafe { Consumer::of_section(ConsumerId::new(1), core::ptr::null(), 0, 0) };
        <LocalPing as Provider<FakeCore>>::attach(p, &FakeCore::new(), &consumer).is_ok()
    }
}

fn nothing(_: &mut Init) {}

/// A module the service must refuse at its commit: it emits a record of a kind nobody owns, which the suite's collector refuses.
fn unowned_record(init: &mut Init) {
    init.record(0x7fff, &[0; 4]);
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

fn fixture(device: u32) -> Fixture {
    Fixture {
        name: "local-ping",
        device,
        service: 0,
        kinds: &[],
        image: |_| {},
        state: |_| Vec::new(),
        a: module(0, nothing),
        b: module(1, nothing),
        a2: module(0, nothing),
        enable: &[],
        parks_rows: false,
        kept: |_, _, _| false,
        parked: |_, _, _| false,
        kept_dsp: |_, _, _| false,
        rows: Rows::NONE,
        absent_rows: None,
        live: None,
        survives: None,
        stateless: true,
        salt_same: &[
            ("memory", "the fixture writes no firmware memory"),
            ("dsp", "the fixture has no DSP section"),
            ("settings", "a load writes no setting"),
            ("state", "the fixture keeps no table for modules"),
        ],
        bad: module(2, unowned_record),
        bad_late: None,
        rules: false,
        parked_knobs: None,
    }
}

#[test]
fn local_ping_passes_the_contract_on_every_profile() {
    for p in ALL.iter() {
        provider_contract::<PingRecipe>(&fixture(p.id));
    }
}

fn counters(core: &FakeCore, d: &ProviderDriver<PingRecipe>) -> (u32, u32, u32) {
    let mut reply = [0u8; COUNTERS_LEN];
    let n = unsafe { d.query(core, OP_COUNTERS, &[], &mut reply) };
    assert_eq!(n, COUNTERS_LEN as i32);
    let word = |i: usize| {
        u32::from_be_bytes([
            reply[i * 4],
            reply[i * 4 + 1],
            reply[i * 4 + 2],
            reply[i * 4 + 3],
        ])
    };
    (word(0), word(1), word(2))
}

#[test]
fn every_consumer_that_comes_up_is_counted_with_or_without_records_and_each_one_that_goes_is_counted_apart(
) {
    let _lock = dkrt_test_support::contract::locked();
    let core = FakeCore::new();
    let d = <ProviderDriver<PingRecipe> as Driver>::start(&core);
    assert_eq!(
        counters(&core, &d),
        (0, 0, 0),
        "a fresh instance counts nothing"
    );
    unsafe {
        // owner 1 comes without records, owner 2 with a section that has none of this service's kinds
        d.attach_without_records(&core, 1);
        let section = [0u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let c = dkrt_abi::service::ApplyCtx {
            owner: 2,
            reg: section.as_ptr(),
            base: 0x4000,
            size: 0x100,
        };
        assert_eq!(d.apply(&core, &c), dkrt_sdk::OK);
        assert_eq!(counters(&core, &d), (2, 0, 0));
        d.with_instance(|p| assert_eq!(p.last_attached(), 2));
        d.remove(&core, 2);
        assert_eq!(counters(&core, &d), (2, 1, 0));
        // a detach of a consumer that never came up is counted too: `detach` is idempotent and the service keeps no per-consumer state here
        d.remove(&core, 1);
        d.remove(&core, 1);
        assert_eq!(counters(&core, &d), (2, 3, 0));
    }
}

#[test]
fn the_tick_counts_in_every_phase_and_the_query_answers_what_the_instance_holds() {
    let _lock = dkrt_test_support::contract::locked();
    let core = FakeCore::new();
    let d = <ProviderDriver<PingRecipe> as Driver>::start(&core);
    unsafe {
        for phase in [0, 1, 2] {
            d.tick(&core, phase);
        }
    }
    d.with_instance(|p| assert_eq!(p.ticks(), 3));
    assert_eq!(counters(&core, &d), (0, 0, 3));
    // an unknown operation and a reply buffer that is too short are refused with their own statuses
    let mut reply = [0u8; COUNTERS_LEN];
    assert_eq!(
        unsafe { d.query(&core, OP_COUNT + 1, &[], &mut reply) },
        E_NOT_FOUND
    );
    assert_eq!(
        unsafe { d.query(&core, OP_COUNTERS, &[], &mut reply[..COUNTERS_LEN - 1]) },
        E_TOO_BIG
    );
}

#[test]
fn a_command_runs_on_the_owner_and_a_refusal_leaves_it_as_it_was() {
    let _lock = dkrt_test_support::contract::locked();
    let core = FakeCore::new();
    let d = <ProviderDriver<PingRecipe> as Driver>::start(&core);
    let mut reply = [0u8; 4];
    assert_eq!(unsafe { d.command(&core, OP_ADVANCE, &[], &mut reply) }, 4);
    assert_eq!(u32::from_be_bytes(reply), 1);
    // no room for the answer, and an operation that is not the service's: refused, and nothing was counted
    assert_eq!(
        unsafe { d.command(&core, OP_ADVANCE, &[], &mut reply[..3]) },
        E_TOO_BIG
    );
    assert_eq!(
        unsafe { d.command(&core, OP_COUNT, &[], &mut reply) },
        E_NOT_FOUND
    );
    d.with_instance(|p| assert_eq!(p.count(), 1));
}

#[test]
fn the_service_may_stop_and_its_instance_is_taken_by_stop() {
    let _lock = dkrt_test_support::contract::locked();
    let core = FakeCore::new();
    let d = <ProviderDriver<PingRecipe> as Driver>::start(&core);
    assert_eq!(
        unsafe { d.teardown_refusal(&core, 1) },
        dkrt_sdk::OK,
        "the default `can_stop` accepts"
    );
    unsafe { d.attach_without_records(&core, 1) };
    unsafe { d.remove(&core, 1) };
    d.stop(&core);
}

#[test]
fn the_count_of_consumers_survives_through_the_state_part_and_a_start_without_bytes_counts_from_zero(
) {
    let _lock = dkrt_test_support::contract::locked();
    let core = FakeCore::new();
    let old = <ProviderDriver<PingRecipe> as Driver>::start(&core);
    unsafe {
        old.attach_without_records(&core, 1);
        old.attach_without_records(&core, 2);
        old.remove(&core, 1);
    }
    let c = &core as *const FakeCore as *const core::ffi::c_void;
    let mut bytes = [0u8; 4];
    assert_eq!(unsafe { old.handle().state_export_max(c) }, 4);
    assert_eq!(unsafe { old.handle().state_export(c, &mut bytes) }, 4);
    assert_eq!(
        bytes,
        2u32.to_be_bytes(),
        "the count is the attaches, whatever the detaches did"
    );
    old.stop(&core);

    let new = <ProviderDriver<PingRecipe> as Driver>::start(&core);
    assert_eq!(
        new.handle().state_versions(),
        Some((STATE_VERSION, STATE_VERSION))
    );
    assert_eq!(
        unsafe { new.handle().state_import(c, Some((STATE_VERSION, &bytes))) },
        dkrt_sdk::OK
    );
    unsafe { new.attach_without_records(&core, 1) };
    let mut reply = [0u8; 4];
    assert_eq!(unsafe { new.query(&core, OP_COUNT, &[], &mut reply) }, 4);
    assert_eq!(
        u32::from_be_bytes(reply),
        3,
        "the carried 2 and the attach of the new copy"
    );
    // bytes of the wrong length are refused (the service's status), and import(None) starts again from zero
    assert_eq!(
        unsafe {
            new.handle()
                .state_import(c, Some((STATE_VERSION, &bytes[..3])))
        },
        dkrt_sdk::E_RANGE
    );
    assert_eq!(unsafe { new.handle().state_import(c, None) }, dkrt_sdk::OK);
    new.with_instance(|p| assert_eq!(p.count(), 0));
}

// ---- the platform table and `Q_LIST` (docs/plans/extensibility.md, cases T1, T3, T4, Q1 at the service's side)

mod table {
    use super::*;
    use dkrt_abi::core_api::CoreApi;
    use dkrt_abi::package::PackageId;
    use dkrt_abi::provider::name_hash;
    use dkrt_abi::provider::query_list::{ListItems, ListRequest, ANY_KIND, CURSOR_END, Q_LIST};
    use dkrt_fixture_local_ping::{ITEM_KIND, PINGS, TABLE};
    use dkrt_sdk::{E_TABLE_FULL, OK};
    use dkrt_tables::{Quiet, Readers, TableDesc};

    const SERVICE: PackageId = PackageId(dkrt_abi::PROVIDER_BASE as u8);
    const FIRST: u16 = 10;
    const GRACE: u8 = 2;

    /// A core whose image has the table `ping_rows` (4 rows; a task reads it, so a service's rows wait `GRACE` passes), and the fixture started in `start_in` of the service.
    fn started(rows: u16) -> (FakeCore, ProviderDriver<PingRecipe>) {
        let core = FakeCore::new();
        let desc = TableDesc::new(
            name_hash(TABLE),
            rows,
            FIRST,
            Readers::UI | Readers::TASK,
            0,
            GRACE,
            &[4, 2],
        )
        .unwrap();
        core.set_tables(&[desc], 0xee);
        core.tables().begin_start(SERVICE);
        let d = <ProviderDriver<PingRecipe> as Driver>::start(&core);
        core.tables().end_start();
        (core, d)
    }

    /// The attach of consumer `owner` with no records, and the service's status.
    fn attach(core: &FakeCore, d: &ProviderDriver<PingRecipe>, owner: u8) -> i32 {
        let c = dkrt_abi::service::ApplyCtx {
            owner,
            reg: core::ptr::null(),
            base: 0,
            size: 0,
        };
        unsafe { d.apply(core, &c) }
    }

    fn list(core: &FakeCore, d: &ProviderDriver<PingRecipe>, kind: u16) -> Vec<(u32, u16, u8)> {
        let mut reply = [0u8; 256];
        let req = ListRequest { kind, cursor: 0 }.to_bytes();
        let n = unsafe { d.query(core, Q_LIST, &req, &mut reply) };
        assert!(n >= 0, "Q_LIST: {n}");
        let items = ListItems::parse(&reply[..n as usize]).unwrap();
        assert_eq!(items.next_cursor(), CURSOR_END);
        items.map(|i| (i.key, i.kind, i.consumer)).collect()
    }

    #[test]
    fn each_attached_consumer_leases_one_row_under_its_id_and_the_service_vacates_none() {
        let _lock = dkrt_test_support::contract::locked();
        let (core, d) = started(4);
        unsafe {
            d.attach_without_records(&core, 1);
            d.attach_without_records(&core, 2);
        }
        let h = {
            core.tables().begin_start(SERVICE);
            let h = core.table(name_hash(TABLE));
            core.tables().end_start();
            h as u32
        };
        // T1: one row each, numbered by the table, and the consumer the table records is the owner id
        assert_eq!(core.table_row(h, 1), FIRST as i32);
        assert_eq!(core.table_row(h, 2), FIRST as i32 + 1);
        assert_eq!(core.table_consumer(h, FIRST as u32), 1);
        assert_eq!(core.table_consumer(h, FIRST as u32 + 1), 2);
        d.with_instance(|p| assert_eq!(p.row_of(2), Some(FIRST as u32 + 1)));
        let w = core.tables();
        let desc = *w.tables().table(name_hash(TABLE)).unwrap().desc();
        assert_eq!(w.writer().column(&desc, 1, 0), 2u32.to_be_bytes());
        drop(w);

        // Q1: the list names each attached consumer with its consumer; after a detach only the others
        assert_eq!(
            list(&core, &d, ANY_KIND),
            [(1, ITEM_KIND, 1), (2, ITEM_KIND, 2)]
        );
        assert_eq!(list(&core, &d, ITEM_KIND + 1), []);
        unsafe { d.remove(&core, 1) };
        assert_eq!(list(&core, &d, ITEM_KIND), [(2, ITEM_KIND, 2)]);
        // the detach did not touch the row: the lifecycle vacates a module's row (free at once, no wait)
        assert_eq!(core.table_consumer(h, FIRST as u32), 1);
        core.tables().vacate(PackageId(0), false);
        assert_eq!(core.table_consumer(h, FIRST as u32), 0);
        assert_eq!(core.table_row(h, 1), dkrt_sdk::E_NOT_FOUND);
        assert_eq!(core.table_info(h).unwrap().leased, 1);
    }

    #[test]
    fn t3_t4_the_services_stop_vacates_what_it_wrote_and_its_memory_waits_the_grace() {
        let _lock = dkrt_test_support::contract::locked();
        let (core, d) = started(4);
        unsafe { d.attach_without_records(&core, 1) };
        {
            let mut w = core.tables();
            assert_eq!(w.vacate(SERVICE, true), 1);
            assert_eq!(
                w.quiet(SERVICE),
                Quiet::Wait,
                "T4: a table a task reads: the service is not quiet yet"
            );
            let desc = *w.tables().table(name_hash(TABLE)).unwrap().desc();
            assert!(
                w.writer().is_vacant(&desc, 0),
                "T3: the vacant value, not the service's"
            );
            w.clock().pass(GRACE as u32);
            assert_eq!(w.sweep(), 1);
            assert_eq!(w.quiet(SERVICE), Quiet::Yes);
        }
        d.stop(&core);
    }

    #[test]
    fn a_full_table_refuses_the_attach_with_its_status_and_a_core_with_no_table_runs_as_before() {
        let _lock = dkrt_test_support::contract::locked();
        let (core, d) = started(1);
        unsafe { assert_eq!(attach(&core, &d, 1), OK) };
        unsafe { assert_eq!(attach(&core, &d, 2), E_TABLE_FULL) };
        assert_eq!(list(&core, &d, ANY_KIND).len(), 1);
        // no table in the image: `table` answers E_CONTEXT or E_MISSING at the start, the service keeps no rows and lists the consumers it counts
        let core = FakeCore::new();
        let d = <ProviderDriver<PingRecipe> as Driver>::start(&core);
        unsafe {
            for owner in 1..=PINGS as u8 {
                d.attach_without_records(&core, owner);
            }
        }
        assert_eq!(list(&core, &d, ANY_KIND).len(), PINGS);
    }
}
