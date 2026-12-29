use dkrt_test_support::contract::Work;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::package::PackageId;
use dkrt_abi::provider::name_hash;
use dkrt_abi::provider::query_list::{ListItems, ListRequest, ANY_KIND, CURSOR_END, Q_LIST};
use dkrt_abi::service::ApplyCtx;
use dkrt_fit::ledger::{
    Aggregate, ClaimError, Owner, OwnerId, PoolKey, ResourceDecl, ResourceLedger, Want,
};
use dkrt_fixture_local_ping::{LocalPing, TABLE};
use dkrt_tables::{Readers, TableDesc};
use std::sync::MutexGuard;
use dkrt_test_support::contract::locked;
use dkrt_test_support::{Driver, FakeCore, ProviderDriver, Recipe, RowBuilder};

/// The package id of the `local-ping` service (the first provider record): the one the fakes start a service as.
pub const SERVICE: PackageId = dkrt_test_support::SERVICE_PACKAGE;
/// UI passes a service's rows wait in the test table (a task reads it).
pub const GRACE: u8 = 2;
/// Consumers the service keeps a row for: the limit of its `pings` pool (the manifest says 8; the table has fewer rows, so a table refusal is reachable too).
pub const PINGS_LIMIT: u32 = 2;
const FIRST: u16 = 10;
const ROWS: u16 = 4;

pub struct PingRecipe;

impl Recipe for PingRecipe {
    type P = LocalPing;
    const WORK: Work = Work::Nothing("a test service: no load or save");
    const NAME: &'static str = "local-ping";
    fn parts(b: RowBuilder<LocalPing>) -> RowBuilder<LocalPing> {
        b.tick().query().state()
    }
}

/// The fixture world of the scenarios: the core with the image's test table, the ledger with the service's pool, and the service started in `start_in`.
pub struct World {
    pub core: FakeCore,
    pub ledger: ResourceLedger,
    pub service: Option<ProviderDriver<PingRecipe>>,
    /// The lock of the service statics, held for the life of the world. It is the last field, so it drops after the service has stopped. Not reentrant: one world per test.
    _lock: MutexGuard<'static, ()>,
}

/// The pool a consumer claims on the service.
pub fn pings() -> PoolKey {
    PoolKey::new(Owner::Package(OwnerId(SERVICE.0)), name_hash("pings"))
}

impl World {
    /// The image has the table `ping_rows`; the service starts and declares `pings`.
    pub fn new() -> World {
        let lock = locked();
        let core = FakeCore::new();
        let desc = TableDesc::new(
            name_hash(TABLE),
            ROWS,
            FIRST,
            Readers::UI | Readers::TASK,
            0,
            GRACE,
            &[4, 2],
        )
        .unwrap();
        core.set_tables(&[desc], 0xee);
        let mut w = World {
            core,
            ledger: ResourceLedger::new(),
            service: None,
            _lock: lock,
        };
        w.start_service();
        w
    }

    /// The service starts (a new copy): its handle is issued only now, and its pool is declared.
    pub fn start_service(&mut self) {
        self.service = Some(<ProviderDriver<PingRecipe> as Driver>::start(&self.core));
        self.ledger
            .declare(
                Owner::Package(OwnerId(SERVICE.0)),
                &ResourceDecl::new(name_hash("pings"), PINGS_LIMIT, Aggregate::Sum),
            )
            .unwrap();
    }

    /// A module of record `rec` comes up: it claims one `pings`, then the service attaches it. The claim's refusal, or the service's status.
    pub fn attach(&mut self, rec: u8) -> Result<(), i32> {
        let owner = rec + 1;
        self.ledger
            .claim(OwnerId(rec), &[Want::new(pings(), 1)])
            .map_err(|e| match e {
                ClaimError::Short(_) => dkrt_sdk::E_PLAN_FIT,
                ClaimError::Full => dkrt_sdk::E_TABLE_FULL,
            })?;
        let c = ApplyCtx {
            owner,
            reg: core::ptr::null(),
            base: 0,
            size: 0,
        };
        let r = unsafe { self.service.as_ref().unwrap().apply(&self.core, &c) };
        if r != 0 {
            self.ledger.release(OwnerId(rec));
            return Err(r);
        }
        Ok(())
    }

    /// The module of record `rec` goes down: the service detaches it, the lifecycle vacates its rows (free at once), its claims are released.
    pub fn detach(&mut self, rec: u8) {
        unsafe { self.service.as_ref().unwrap().remove(&self.core, rec + 1) };
        self.core.tables().vacate(PackageId(rec), false);
        self.ledger.release(OwnerId(rec));
    }

    /// The service stops for a reload: it is vacated (its rows hold vacant values, they wait out the grace), the grace goes by, it is quiet, its pool goes, it is gone.
    pub fn stop_service(&mut self) {
        {
            let mut t = self.core.tables();
            t.vacate(SERVICE, true);
            t.clock().pass(GRACE as u32);
            t.sweep();
            assert_eq!(t.quiet(SERVICE), dkrt_tables::Quiet::Yes);
        }
        self.ledger.release(OwnerId(SERVICE.0));
        self.ledger
            .withdraw(Owner::Package(OwnerId(SERVICE.0)))
            .unwrap();
        self.service.take().unwrap().stop(&self.core);
    }

    /// The handle of the table, as the service holds it.
    pub fn handle(&self) -> u32 {
        self.core.tables().begin_start(SERVICE);
        let h = self.core.table(name_hash(TABLE));
        self.core.tables().end_start();
        h as u32
    }

    /// The items `Q_LIST` gives: key, kind, consumer.
    pub fn list(&self, kind: u16) -> Vec<(u32, u16, u8)> {
        let mut reply = [0u8; 256];
        let req = ListRequest { kind, cursor: 0 }.to_bytes();
        let n = unsafe {
            self.service
                .as_ref()
                .unwrap()
                .query(&self.core, Q_LIST, &req, &mut reply)
        };
        assert!(n >= 0, "Q_LIST: {n}");
        let items = ListItems::parse(&reply[..n as usize]).unwrap();
        assert_eq!(items.next_cursor(), CURSOR_END);
        items.map(|i| (i.key, i.kind, i.consumer)).collect()
    }

    /// Whether the row `place` (0 for the first) of the table holds the vacant value in every column.
    pub fn vacant(&self, place: u16) -> bool {
        let t = self.core.tables();
        let desc = *t.tables().table(name_hash(TABLE)).unwrap().desc();
        t.writer().is_vacant(&desc, place)
    }

    /// The aligned words of the table's rows that fall in `range` (pointers into that memory).
    pub fn words_in(&self, range: core::ops::Range<u32>) -> usize {
        let t = self.core.tables();
        let desc = *t.tables().table(name_hash(TABLE)).unwrap().desc();
        t.writer().words_in(&desc, range)
    }
}

pub const ALL_KINDS: u16 = ANY_KIND;
