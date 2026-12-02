//! The capacity of the platform tables as pools of the ledger (docs/plans/extensibility.md section 6.2): each table of the image is a core pool `table.<name>` of its capacity in rows,
//! declared at boot. The holder service claims it at load, and a second claimant is refused with the holder named (`PoolShort::holder`). A row that is stuck is lost until restart: the pool's
//! limit is lowered by it (`ResourceLedger::lower`), so the ledger never promises a row the table cannot give.
use dkrt_abi::plan::table_pool;
use dkrt_fit::ledger::{
    Aggregate, ClaimError, LedgerError, Owner, OwnerId, PoolKey, ResourceDecl, ResourceLedger, Want,
};
use dkrt_tables::PlatformTables;

/// The ledger's view of the platform tables. It holds no state: the pools live in the ledger, the rows in the tables.
pub struct TablePools;

impl TablePools {
    /// The pool of the table `name`.
    pub const fn key(name: u32) -> PoolKey {
        PoolKey::new(Owner::Core, table_pool(name))
    }

    /// Declares a pool of the capacity of each table of the image. `Duplicate` when the pools exist already.
    pub fn declare(
        ledger: &mut ResourceLedger,
        tables: &PlatformTables,
    ) -> Result<(), LedgerError> {
        for t in tables.report() {
            let decl = ResourceDecl::new(table_pool(t.name), t.capacity as u32, Aggregate::Sum);
            ledger.declare(Owner::Core, &decl)?;
        }
        Ok(())
    }

    /// The holder `service` claims `rows` of the table `name` (`None`: every row the pool has left, as the holder of a table that is not shared does). Short, naming the
    /// holder, when another service holds rows that the claim needs; a claim on a table that is not declared is short with nothing free.
    pub fn hold(
        ledger: &mut ResourceLedger,
        service: OwnerId,
        name: u32,
        rows: Option<u32>,
    ) -> Result<(), ClaimError> {
        let key = TablePools::key(name);
        let units = rows
            .or_else(|| ledger.pool_report(key).map(|r| r.limit()))
            .unwrap_or(1);
        ledger.claim(service, &[Want::new(key, units)])
    }

    /// Lowers the pool of each table to its capacity less its stuck rows. Safe to repeat: a row stays stuck, so the limit only follows the count.
    pub fn retain(ledger: &mut ResourceLedger, tables: &PlatformTables) {
        for t in tables.report() {
            let key = TablePools::key(t.name);
            if let Some(now) = ledger.pool_report(key) {
                let kept = (t.capacity as u32).saturating_sub(t.stuck as u32);
                ledger.lower(key, now.limit().saturating_sub(kept));
            }
        }
    }
}

#[cfg(test)]
mod tests;
