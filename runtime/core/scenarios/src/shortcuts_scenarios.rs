//! The shortcuts service on the shared platform table `key_subscribers` (docs/plans/extensibility.md, section 7): its one row from start to stop, started as the runtime starts
//! it (the handle only inside `start_in`) over the fake table, beside the row another service holds. What it lists and captures is the crate's own tests.
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::package::PackageId;
use dkrt_abi::provider::name_hash;
use dkrt_abi::shared::Shared;
use dkrt_svc_shortcuts::chords::KeyMode;
use dkrt_svc_shortcuts::page::TopPage;
use dkrt_svc_shortcuts::shortcuts::Shortcuts;
use dkrt_svc_shortcuts::subscription::{KeyRoutine, TABLE};
use dkrt_tables::{Quiet, Readers, TableDesc};
use dkrt_test_support::contract::locked;
use dkrt_test_support::contract::Work;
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

    fn main_page<C: CoreApi>(_core: &C) -> bool {
        false
    }

    fn key_down<C: CoreApi>(_core: &C, _id: u32) -> bool {
        false
    }

    fn mode() -> &'static Shared<KeyMode> {
        static MODE: Shared<KeyMode> = Shared::new(KeyMode::new());
        &MODE
    }
}

struct ShortcutsRecipe;

impl Recipe for ShortcutsRecipe {
    type P = Shortcuts<Routine>;
    const WORK: Work = Work::Nothing("a test service: no load or save");
    const NAME: &'static str = "shortcuts";
    fn parts(b: RowBuilder<Self::P>) -> RowBuilder<Self::P> {
        b.tick()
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
    d.with_instance(|s| assert_eq!(s.bindings().count(), 0));
}
