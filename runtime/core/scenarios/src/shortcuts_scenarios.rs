//! The shortcuts service on the shared platform table `key_subscribers` (docs/plans/extensibility.md, section 7): its one row, its `Q_LIST` of the bindings with the module that
//! registered each, across a module reload and a service reload, started as the runtime starts it (the handle only inside `start_in`) over the fake table.
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::package::PackageId;
use dkrt_abi::provider::name_hash;
use dkrt_abi::provider::query_list::{ListItems, ListRequest, ANY_KIND, CURSOR_END, Q_LIST};
use dkrt_sdk::key_pair::KeyPair;
use dkrt_sdk::key_range::KeyRange;
use dkrt_svc_shortcuts::bindings::Binding;
use dkrt_svc_shortcuts::page::TopPage;
use dkrt_svc_shortcuts::query::LIST_KIND_BINDING;
use dkrt_svc_shortcuts::shortcuts::Shortcuts;
use dkrt_svc_shortcuts::subscription::{KeyRoutine, TABLE};
use dkrt_tables::{Quiet, Readers, TableDesc};
use dkrt_test_support::contract::locked;
use dkrt_test_support::{Driver, FakeCore, ProviderDriver, Recipe, RowBuilder, SERVICE_PACKAGE};

const ROUTINE: u32 = 0x4012_3450;
const ROWS: u16 = 4;

struct Routine;

impl KeyRoutine for Routine {
    fn address() -> u32 {
        ROUTINE
    }

    fn top_page<C: CoreApi>(_core: &C) -> Option<TopPage> {
        None
    }
}

struct ShortcutsRecipe;

impl Recipe for ShortcutsRecipe {
    type P = Shortcuts<Routine>;
    const NAME: &'static str = "shortcuts";
    fn parts(b: RowBuilder<Self::P>) -> RowBuilder<Self::P> {
        b.tick().query()
    }
}

type Driven = ProviderDriver<ShortcutsRecipe>;

/// The image has the shared table with its vacant value null, and a second service already holds a row of it (it keeps its row whatever the shortcuts service does).
fn core_with_the_table() -> FakeCore {
    let core = FakeCore::new();
    let desc = TableDesc::new(name_hash(TABLE), ROWS, 0, Readers::UI, 1, 0, &[4]).unwrap();
    core.set_tables(&[desc], 0);
    core.tables().begin_start(PackageId(SERVICE_PACKAGE.0 + 1));
    let h = dkrt_abi::core_api::CoreApi::table(&core, name_hash(TABLE));
    assert!(dkrt_abi::core_api::CoreApi::table_hold_free(&core, h as u32, 77, &[0, 0, 0, 9]) >= 0);
    core.tables().end_start();
    core
}

fn column(core: &FakeCore) -> Vec<Vec<u8>> {
    let t = core.tables();
    let d = *t.tables().table(name_hash(TABLE)).unwrap().desc();
    (0..ROWS).map(|r| t.writer().column(&d, r, 0)).collect()
}

fn binding(owner: u8, keys: [u8; 2], id: &str) -> Binding {
    let mut b = Binding::free();
    b.owner = owner;
    b.keys = KeyPair::new(keys[0], KeyRange::single(keys[1]));
    b.label[..id.len()].copy_from_slice(id.as_bytes());
    b
}

/// `Q_LIST` of the service: (keys, consumer, label).
fn list(d: &Driven, core: &FakeCore) -> Vec<(u32, u8, String)> {
    let mut reply = [0u8; 512];
    let req = ListRequest {
        kind: ANY_KIND,
        cursor: 0,
    }
    .to_bytes();
    let n = unsafe { d.query(core, Q_LIST, &req, &mut reply) };
    assert!(n >= 0, "Q_LIST: {n}");
    let items = ListItems::parse(&reply[..n as usize]).unwrap();
    assert_eq!(items.next_cursor(), CURSOR_END);
    items
        .map(|i| {
            assert_eq!(i.kind, LIST_KIND_BINDING);
            let id = i.body[4..28].split(|&c| c == 0).next().unwrap();
            (i.key, i.consumer, String::from_utf8(id.to_vec()).unwrap())
        })
        .collect()
}

/// A module (record `rec`) goes down: the service detaches it, the lifecycle vacates its rows.
fn module_down(d: &Driven, core: &FakeCore, rec: u8) {
    unsafe { d.remove(core, rec + 1) };
    core.tables().vacate(PackageId(rec), false);
}

#[test]
fn q_list_names_the_module_of_each_binding_and_follows_a_module_reload() {
    let _lock = locked();
    let core = core_with_the_table();
    let d = <Driven as Driver>::start(&core);
    d.with_instance(|s| {
        s.bindings_mut().bind(binding(1, [1, 2], "hint"));
        s.bindings_mut().bind(binding(2, [1, 3], "other"));
        s.bindings_mut().bind(binding(2, [1, 4], "third"));
    });
    let key = |a: u32, b: u32| a << 8 | b;
    assert_eq!(
        list(&d, &core),
        [
            (key(1, 2), 1, "hint".into()),
            (key(1, 3), 2, "other".into()),
            (key(1, 4), 2, "third".into())
        ]
    );
    // module 1 goes down: only module 2's bindings are listed; it comes back and is listed again
    module_down(&d, &core, 0);
    assert_eq!(
        list(&d, &core).iter().map(|i| i.1).collect::<Vec<_>>(),
        [2, 2]
    );
    d.with_instance(|s| s.bindings_mut().bind(binding(1, [1, 2], "hint")));
    assert_eq!(list(&d, &core).len(), 3);
}

#[test]
fn the_service_holds_one_row_of_the_shared_table_from_start_to_stop_and_the_other_services_row_stays(
) {
    let _lock = locked();
    let core = core_with_the_table();
    let routine = ROUTINE.to_be_bytes().to_vec();
    let theirs = vec![0, 0, 0, 9];
    let d = <Driven as Driver>::start(&core);
    assert_eq!(
        column(&core),
        [theirs.clone(), routine.clone(), vec![0; 4], vec![0; 4]]
    );
    // the service stops: the table writes null over its row (the service writes nothing), the row is free after the grace (none: the walk is in the UI task), the other's row is untouched
    core.tables().vacate(SERVICE_PACKAGE, true);
    assert_eq!(core.tables().quiet(SERVICE_PACKAGE), Quiet::Yes);
    d.stop(&core);
    assert_eq!(
        column(&core),
        [theirs.clone(), vec![0; 4], vec![0; 4], vec![0; 4]]
    );
    // the new copy takes a row again, and starts with no binding
    let d = <Driven as Driver>::start(&core);
    assert_eq!(column(&core)[1], routine);
    assert_eq!(list(&d, &core), []);
}
