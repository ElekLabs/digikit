//! The service's side of the platform tables in the contract suite (docs/plans/extensibility.md, section 7, rules (b) and (c); `rows_after_stop`): a provider's `start_in` opens its tables as the runtime
//! lets it (inside the start, as the package `SERVICE_PACKAGE`), and after the service stops (`remove_owner`, the grace, the sweep) every row of every table of the image holds the vacant value,
//! none holds a word that points into the owner object, and the package is quiet.
use crate::contract::Fixture;
use crate::provider_driver::{Recipe, RowBuilder};
use crate::FakeCore;
use dkrt_abi::package::PackageId;
use dkrt_tables::Quiet;

/// The package id the fakes give the service under test: the first provider record.
pub const SERVICE_PACKAGE: PackageId = PackageId(dkrt_abi::PROVIDER_BASE as u8);

/// UI passes that outlast the grace of any table (the grace is a `u8`).
const GRACE_PASSES: u32 = u8::MAX as u32 + 1;

/// Runs `start` as the runtime runs a service's start: the handle of a table is issued only now (`CoreApi::table`).
pub fn starting<T>(core: &FakeCore, start: impl FnOnce() -> T) -> T {
    core.tables().begin_start(SERVICE_PACKAGE);
    let out = start();
    core.tables().end_start();
    out
}

/// `rows_after_stop` for the provider `R`: start it on the fixture's image, take it down the way the lifecycle does, and check what its rows hold.
pub(crate) fn rows_after_stop<R: Recipe>(f: &Fixture) {
    let _g = crate::contract::locked();
    let mut core = FakeCore::new();
    core.device = f.device;
    (f.image)(&mut core);
    let started = R::parts(RowBuilder::<R::P>::new(R::name()))
        .start(&core)
        .unwrap_or_else(|e| panic!("{}: start refused with {e}", R::name()));
    let at = started.owner_range::<R::P>();
    let placed: u32 = core
        .tables()
        .tables()
        .report()
        .map(|t| u32::from(t.leased + t.held))
        .sum();
    // the lifecycle: the rows the service wrote hold vacant values at once, the grace goes by, the sweep frees them, then the service stops and its memory goes
    {
        let mut t = core.tables();
        assert_eq!(
            t.vacate(SERVICE_PACKAGE, true),
            placed,
            "{}: rows vacated",
            R::name()
        );
        t.clock().pass(GRACE_PASSES);
        t.sweep();
        assert_eq!(t.quiet(SERVICE_PACKAGE), Quiet::Yes, "{}", R::name());
    }
    started.stop(&core);
    let t = core.tables();
    for table in t.tables().report() {
        let desc = *t.tables().table(table.name).unwrap().desc();
        for row in 0..desc.capacity() {
            assert!(
                t.writer().is_vacant(&desc, row),
                "{}: row {row} of table {:#x} is not vacant after the stop",
                R::name(),
                table.name
            );
        }
        assert_eq!(
            t.writer().words_in(&desc, at.0 as u32..at.1 as u32),
            0,
            "{}: a row of table {:#x} points into the stopped service",
            R::name(),
            table.name
        );
    }
}
