//! The tables of the image as pools of the ledger (docs/plans/extensibility.md section 6.2): the `ping_rows` table is a core pool of its capacity, the `local-ping` service holds it,
//! a second claimant is refused with the holder named, and a stuck row lowers the pool until restart.
use super::*;
use dkrt_abi::provider::name_hash;
use dkrt_fit::ledger::{ClaimError, OwnerId};
use dkrt_fixture_local_ping::TABLE;
use dkrt_lifecycle::TablePools;
use dkrt_tables::{Quiet, STUCK_POLLS};

const ROWS: u32 = 4;
const OTHER: OwnerId = OwnerId(SERVICE.0 + 1);

fn holder_world() -> World {
    let mut w = World::new();
    TablePools::declare(&mut w.ledger, w.core.tables().tables()).unwrap();
    TablePools::hold(&mut w.ledger, OwnerId(SERVICE.0), name_hash(TABLE), None).unwrap();
    w
}

fn pool(w: &World) -> (u32, u32) {
    let r = w
        .ledger
        .pool_report(TablePools::key(name_hash(TABLE)))
        .unwrap();
    (r.limit(), r.used())
}

#[test]
fn the_service_holds_its_table_and_a_second_claimant_is_refused_naming_it() {
    let mut w = holder_world();
    assert_eq!(pool(&w), (ROWS, ROWS));
    let Err(ClaimError::Short(short)) =
        TablePools::hold(&mut w.ledger, OTHER, name_hash(TABLE), Some(1))
    else {
        panic!("the table has a holder")
    };
    assert_eq!(short.holder(), Some(OwnerId(SERVICE.0)));
    assert_eq!(short.pool(), TablePools::key(name_hash(TABLE)));
    // the holder stops: its claim is released and the other may hold the table
    w.ledger.release(OwnerId(SERVICE.0));
    TablePools::hold(&mut w.ledger, OTHER, name_hash(TABLE), None).unwrap();
}

#[test]
fn a_stuck_row_lowers_the_pool_by_one_until_restart() {
    let mut w = holder_world();
    w.attach(0).unwrap();
    // the service's row never settles: it is stuck after the bound
    {
        let mut t = w.core.tables();
        let desc = *t.tables().table(name_hash(TABLE)).unwrap().desc();
        for place in 0..ROWS as u16 {
            t.writer_mut().settle_after(&desc, place, usize::MAX);
        }
        t.vacate(SERVICE, true);
        for _ in 0..STUCK_POLLS {
            t.clock().pass(1);
            t.sweep();
        }
        assert_eq!(t.quiet(SERVICE), Quiet::Stuck);
    }
    w.ledger.release(OwnerId(SERVICE.0));
    let stuck = u32::from(
        w.core
            .tables()
            .tables()
            .table(name_hash(TABLE))
            .unwrap()
            .report()
            .stuck,
    );
    assert!(stuck >= 1, "the row is stuck");
    // the limit follows the table, and repeating it changes nothing more
    for _ in 0..2 {
        TablePools::retain(&mut w.ledger, w.core.tables().tables());
        assert_eq!(pool(&w), (ROWS - stuck, 0));
    }
    // the service comes back and holds what is left; the other claimant is short of it
    TablePools::hold(&mut w.ledger, OwnerId(SERVICE.0), name_hash(TABLE), None).unwrap();
    assert_eq!(pool(&w), (ROWS - stuck, ROWS - stuck));
    assert!(TablePools::hold(&mut w.ledger, OTHER, name_hash(TABLE), Some(1)).is_err());
}
