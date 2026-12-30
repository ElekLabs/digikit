//! `[[service.uses]]` of a service manifest (docs/plans/extensibility.md sections 4.3 and 6.2): rows of a shared platform table the service takes. A table the service holds
//! whole is its `table:` limit instead. The packer lowers each entry to a `USES` item (`dkheader::TABLE_ROWS_OWNER`), which the ledger counts against the pool `table.<name>`.

use serde::Deserialize;

/// One `[[service.uses]]`: `rows` rows of the shared platform table `table`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ServiceUse {
    /// The name of the platform table (`[[table]]` of a platform module).
    pub table: String,
    /// The rows the service takes: at least 1.
    pub rows: u32,
}
