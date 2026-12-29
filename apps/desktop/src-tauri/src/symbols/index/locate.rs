//! Which function of a release holds an address. The unit of an address and of an entry is the
//! processor's own: bytes on ColdFire, short words on SHARC.

use dkaddrmap::{Cpu, call_site};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::{FirmwareIndex, FunctionRef, Processor, release_database::ReleaseDatabase, sql_error};

#[derive(Clone, Copy, Debug, Deserialize)]
pub(crate) struct Address {
    pub(crate) cpu: Processor,
    pub(crate) address: u32,
    /// A return address: the function of the call before it is meant.
    #[serde(default)]
    pub(crate) ret: bool,
}

/// The function that holds an address.
#[derive(Debug, Serialize)]
pub(crate) struct Located {
    #[serde(flatten)]
    pub(crate) function: FunctionRef,
    /// From the entry to the address that was asked about.
    pub(crate) offset: i64,
}

/// The answer about one address.
#[derive(Debug, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub(crate) enum Location {
    Found(Located),
    /// No function of the database holds it.
    Unknown,
    /// The processor has no database that is ready.
    NoDatabase,
}

impl Processor {
    /// The bytes that one step of an address covers.
    fn bytes_per_address(self) -> i64 {
        match self {
            Processor::Sharc => 2,
            Processor::Coldfire => 1,
        }
    }

    fn address_map_cpu(self) -> Cpu {
        match self {
            Processor::Sharc => Cpu::Sharc,
            Processor::Coldfire => Cpu::Cf,
        }
    }
}

impl FirmwareIndex {
    /// One answer for each address, in their order.
    pub(crate) fn locate(&self, addresses: &[Address]) -> Result<Vec<Location>, String> {
        let mut longest: [Option<i64>; 2] = [None; 2];
        addresses
            .iter()
            .map(|asked| {
                let database = self.database(asked.cpu);
                let Some(db) = database.ready() else {
                    return Ok(Location::NoDatabase);
                };
                let reach = match &mut longest[asked.cpu as usize] {
                    Some(reach) => *reach,
                    unread => *unread.insert(reach(db, asked.cpu).map_err(sql_error)?),
                };
                holder(database, db, asked, reach)
                    .map(|found| found.map_or(Location::Unknown, Location::Found))
                    .map_err(sql_error)
            })
            .collect()
    }
}

/// The addresses that the longest function of a database covers. No function that starts further back holds an address, so
/// that the search for one in no function ends there instead of walking to the first function of the image.
fn reach(db: &Connection, cpu: Processor) -> rusqlite::Result<i64> {
    db.query_row("SELECT COALESCE(MAX(size), 0) FROM x_function", [], |row| {
        row.get::<_, i64>(0)
    })
    .map(|size| size / cpu.bytes_per_address())
}

fn holder(
    database: &ReleaseDatabase,
    db: &Connection,
    asked: &Address,
    reach: i64,
) -> rusqlite::Result<Option<Located>> {
    let address = u64::from(asked.address);
    let looked_up = if asked.ret {
        call_site(asked.cpu.address_map_cpu(), address)
    } else {
        address
    };
    let Ok(looked_up) = i64::try_from(looked_up) else {
        return Ok(None);
    };
    db.prepare_cached(&format!(
        "SELECT {} FROM x_function f WHERE f.entry <= ?1 AND f.entry >= ?1 - ?3 \
         AND (f.entry = ?1 OR ?1 < f.entry + f.size / ?2) ORDER BY f.entry DESC LIMIT 1",
        FunctionRef::COLUMNS
    ))?
    .query_row([looked_up, asked.cpu.bytes_per_address(), reach], |row| {
        let function = FunctionRef::from_row(database, row)?;
        let offset = i64::from(asked.address) - function.entry;
        Ok(Located { function, offset })
    })
    .optional()
}

#[cfg(test)]
mod tests;
