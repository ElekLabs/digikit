//! The platform tables of an image (docs/plans/extensibility.md, section 3.3): a module's `[[table]]` declarations become one flashed descriptor each
//! (`dk_table_desc`, `sdk/include/dk/platform/table.h`: a 32-byte header and 12 bytes for each column), the zeroed row-state reserve that follows it, and two entries of the image's info
//! table, `tables` (the descriptors) and `platform_set` (the platform modules applied). The runtime binds every descriptor at boot.
//!
//! This file is pure: capacities come from the device's `[limits]`, addresses from an evaluator the caller gives (the expressions of the manifest name the symbols of the linked image).

use crate::error::*;
use serde::{Deserialize, Serialize};

/// The info table entry that holds the descriptors: `count`, then one descriptor address each.
pub const TABLES_ENTRY: &str = "tables";
/// The info table entry that holds the platform modules applied: `count`, then `(name hash of the module id, version)` for each.
pub const PLATFORM_SET_ENTRY: &str = "platform_set";

/// `DKPT`.
const MAGIC: u32 = 0x444b_5054;
const HEADER_BYTES: usize = 32;
const COLUMN_BYTES: usize = 12;
/// Bytes of the row state of one row (`dkrt_tables::ROW_BYTES`).
pub const STATE_BYTES: usize = 12;
/// `dkrt_tables::COLUMNS_MAX`.
pub const COLUMNS_MAX: usize = 8;
/// `vacant_row` of a column with no vacant row (`i16::MIN`): the vacant value is `vacant_word`.
const NO_ROW: u16 = 0x8000;
const SHARED: u8 = 1;

/// `[[table]]`: one platform table of the module's firmware tables. The runtime fills and vacates its rows for a service.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableDef {
    /// The table's name; the runtime finds it by the hash of this name.
    pub name: String,
    /// The `[limits]` key of the device file whose value is the number of rows (times `per`). A device the table is declared for has the key; with 0 it has no such table.
    pub limit: String,
    #[serde(default = "one")]
    pub per: u64,
    /// Expression: the firmware number of row 0 of the table.
    pub first: String,
    /// Reader classes: `task`, `ui`, `above_ui`, `irq` (the `CTX_*` of the hook contexts).
    pub readers: Vec<String>,
    /// Several services claim rows of the table.
    #[serde(default)]
    pub shared: bool,
    /// UI passes between a service's `remove_owner` and the free of its rows; 0 with no task reader.
    #[serde(default)]
    pub grace: u8,
    /// Expression: the platform's own fill function `int32_t (number, bytes)`; absent: the runtime copies the columns.
    #[serde(default)]
    pub fill: Option<String>,
    /// Expression: the platform's own vacate function `void (number)`; absent: the runtime copies the vacant values.
    #[serde(default)]
    pub vacate: Option<String>,
    #[serde(default)]
    pub devices: Vec<String>,
    /// The columns, the first being the one the firmware reads to find the row (written last by a fill, first by a vacate).
    pub column: Vec<ColumnDef>,
}

fn one() -> u64 {
    1
}

/// `[[table.column]]`: one column of a table, a firmware array indexed by the row's firmware number.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColumnDef {
    /// Expression: the address of the row `origin` of the array. Absent: the column has no memory of its own (the platform's fill and vacate functions write the table), and `bytes`
    /// is the width of that column's part of the bytes a fill takes.
    #[serde(default)]
    pub base: Option<String>,
    /// Expression: the firmware number of the row at `base` (default 0).
    #[serde(default)]
    pub origin: Option<String>,
    /// Expression: the bytes of one row in the column.
    pub bytes: String,
    /// Expression: the firmware number of the row of this column whose bytes are the vacant value (the gap, template or fallback row of the image). Absent: `vacant_word` repeated.
    #[serde(default)]
    pub vacant: Option<String>,
    #[serde(default)]
    pub vacant_word: u32,
}

/// A table sized for one device: its declaration, the module that declares it and the rows.
#[derive(Clone, Debug)]
pub struct PlannedTable<'a> {
    pub owner: String,
    pub def: &'a TableDef,
    pub capacity: u16,
}

impl PlannedTable<'_> {
    /// Bytes of the descriptor: the header and the columns. The row state follows it as zeroed RAM (`state_bytes`).
    pub fn desc_bytes(&self) -> usize {
        HEADER_BYTES + COLUMN_BYTES * self.def.column.len()
    }

    /// Bytes of the row-state reserve.
    pub fn state_bytes(&self) -> usize {
        STATE_BYTES * self.capacity as usize
    }
}

/// The tables of `defs` that the device has: the capacity of each is the device's `[limits]` value of its key times `per`; a table whose capacity is 0 is left out. `limit_of` is
/// the device's limit by name (`None`: the key is not in the file, which is an error).
pub fn plan<'a>(
    defs: impl IntoIterator<Item = (String, &'a TableDef)>,
    limit_of: &dyn Fn(&str) -> Option<u64>,
) -> Result<Vec<PlannedTable<'a>>> {
    let mut out: Vec<PlannedTable<'a>> = vec![];
    for (owner, def) in defs {
        let rows = limit_of(&def.limit)
            .ok_or_else(|| {
                err!(
                    "{owner}: table {}: the device has no `[limits] {}` (0 says it has no rows)",
                    def.name,
                    def.limit
                )
            })?
            .saturating_mul(def.per);
        if rows == 0 {
            continue;
        }
        let capacity = u16::try_from(rows).map_err(|_| {
            err!(
                "{owner}: table {}: {rows} rows do not fit a halfword",
                def.name
            )
        })?;
        if def.column.is_empty() || def.column.len() > COLUMNS_MAX {
            return Err(err!(
                "{owner}: table {} has {} columns (1 to {COLUMNS_MAX})",
                def.name,
                def.column.len()
            ));
        }
        let hash = dkheader::name_hash(&def.name);
        if let Some(other) = out
            .iter()
            .find(|t| dkheader::name_hash(&t.def.name) == hash)
        {
            return Err(err!(
                "{owner}: table {} has the name hash of {} ({})",
                def.name,
                other.def.name,
                other.owner
            ));
        }
        out.push(PlannedTable {
            owner,
            def,
            capacity,
        });
    }
    Ok(out)
}

/// One column as it is flashed.
#[derive(Clone, Debug, Serialize)]
pub struct PlanColumn {
    /// The address of the row of firmware number `first`: row 0 of the table.
    pub base: u64,
    pub stride: u16,
    /// Rows from row 0 to the vacant row (negative: below the table); `None`: the vacant word repeated.
    pub vacant_row: Option<i16>,
    pub vacant_word: u32,
    /// The image bytes the column and its vacant row span, as hex, from `span_addr` (the plan's record for the host assembly test).
    pub span_addr: u64,
    pub span_hex: String,
}

/// One table as it is flashed (the plan's record).
#[derive(Clone, Debug, Serialize)]
pub struct PlanTable {
    pub name: String,
    pub hash: u32,
    pub owner: String,
    /// The address of the descriptor; the row-state reserve is at `addr + desc_bytes` for `capacity * 12` bytes.
    pub addr: u64,
    pub desc_hex: String,
    pub state: u64,
    pub capacity: u16,
    pub first: u16,
    pub columns: Vec<PlanColumn>,
}

/// The descriptor and the columns of `t`, with every expression evaluated by `eval`. `at` is the address of the descriptor; the row state is at `at + desc_bytes()`.
pub fn build(
    t: &PlannedTable,
    at: u64,
    eval: &dyn Fn(&str) -> Result<i64>,
) -> Result<(Vec<u8>, PlanTable)> {
    let d = t.def;
    let who = format!("{}: table {}", t.owner, d.name);
    let value = |what: &str, src: &str| -> Result<i64> {
        eval(src).map_err(|e| err!("{who}: {what} `{src}`: {e}"))
    };
    let word = |what: &str, v: i64| -> Result<u32> {
        u32::try_from(v).map_err(|_| err!("{who}: {what} {v:#x} is not a 32-bit address"))
    };
    let first = u16::try_from(value("first", &d.first)?)
        .map_err(|_| err!("{who}: first `{}` is not a halfword", d.first))?;
    let mut readers = 0u8;
    for r in &d.readers {
        readers |= match r.as_str() {
            "task" => 1,
            "ui" => 2,
            "above_ui" => 4,
            "irq" => 8,
            other => {
                return Err(err!(
                    "{who}: reader class {other:?} (task, ui, above_ui, irq)"
                ));
            }
        };
    }
    if readers == 0 {
        return Err(err!("{who}: no reader class"));
    }
    let function = |what: &str, src: &Option<String>| -> Result<u32> {
        match src {
            None => Ok(0),
            Some(s) => word(what, value(what, s)?),
        }
    };
    let fill = function("fill", &d.fill)?;
    let vacate = function("vacate", &d.vacate)?;
    let state = at + t.desc_bytes() as u64;
    let mut out = Vec::with_capacity(t.desc_bytes());
    out.extend_from_slice(&MAGIC.to_be_bytes());
    out.extend_from_slice(&dkheader::name_hash(&d.name).to_be_bytes());
    out.extend_from_slice(&t.capacity.to_be_bytes());
    out.extend_from_slice(&first.to_be_bytes());
    out.push(readers);
    out.push(d.column.len() as u8);
    out.push(if d.shared { SHARED } else { 0 });
    out.push(d.grace);
    out.extend_from_slice(&fill.to_be_bytes());
    out.extend_from_slice(&vacate.to_be_bytes());
    out.extend_from_slice(&word("columns", (at + HEADER_BYTES as u64) as i64)?.to_be_bytes());
    out.extend_from_slice(&word("state", state as i64)?.to_be_bytes());
    let mut columns = vec![];
    for (i, c) in d.column.iter().enumerate() {
        let stride = u16::try_from(value("bytes", &c.bytes)?)
            .ok()
            .filter(|s| *s != 0)
            .ok_or_else(|| err!("{who}: column {i}: bytes `{}` is not 1 to 65535", c.bytes))?;
        let origin = match &c.origin {
            Some(o) => value("origin", o)?,
            None => 0,
        };
        let base = match &c.base {
            Some(b) => {
                let at = value("base", b)? + (i64::from(first) - origin) * i64::from(stride);
                u64::from(word("column base", at)?)
            }
            None => 0,
        };
        let vacant_row = match &c.vacant {
            Some(v) => {
                let rows = value("vacant", v)? - i64::from(first);
                let rows = i16::try_from(rows)
                    .ok()
                    .filter(|r| (*r as u16) != NO_ROW)
                    .ok_or_else(|| {
                        err!("{who}: column {i}: the vacant row is {rows} rows from row 0")
                    })?;
                Some(rows)
            }
            None => None,
        };
        out.extend_from_slice(&(base as u32).to_be_bytes());
        out.extend_from_slice(&stride.to_be_bytes());
        out.extend_from_slice(&vacant_row.map_or(NO_ROW, |r| r as u16).to_be_bytes());
        out.extend_from_slice(&c.vacant_word.to_be_bytes());
        columns.push(PlanColumn {
            base,
            stride,
            vacant_row,
            vacant_word: c.vacant_word,
            span_addr: 0,
            span_hex: String::new(),
        });
    }
    debug_assert_eq!(out.len(), t.desc_bytes());
    let plan = PlanTable {
        name: d.name.clone(),
        hash: dkheader::name_hash(&d.name),
        owner: t.owner.clone(),
        addr: at,
        desc_hex: hex(&out),
        state,
        capacity: t.capacity,
        first,
        columns,
    };
    Ok((out, plan))
}

impl PlanColumn {
    /// The range of image bytes the host test reads for this column: rows 0 to `capacity - 1` and the vacant row.
    pub fn span(&self, capacity: u16) -> Option<(u64, usize)> {
        if self.base == 0 {
            return None;
        }
        let lo = self.vacant_row.map_or(0, |v| i64::from(v).min(0));
        let hi = self
            .vacant_row
            .map_or(i64::from(capacity), |v| i64::from(v) + 1)
            .max(i64::from(capacity));
        let stride = i64::from(self.stride);
        Some((
            (self.base as i64 + lo * stride) as u64,
            ((hi - lo) * stride) as usize,
        ))
    }
}

/// The `tables` entry: the number of descriptors, then the address of each.
pub fn tables_block(descriptors: &[u64]) -> Vec<u8> {
    let mut b = (descriptors.len() as u32).to_be_bytes().to_vec();
    for d in descriptors {
        b.extend_from_slice(&(*d as u32).to_be_bytes());
    }
    b
}

/// The `platform_set` entry: the number of platform modules, then the hash of each module's id and its version `major << 16 | minor << 8 | patch` (a part that is no number reads 0).
pub fn platform_set_block(modules: &[(&str, &str)]) -> Vec<u8> {
    let mut b = (modules.len() as u32).to_be_bytes().to_vec();
    for (id, version) in modules {
        b.extend_from_slice(&dkheader::name_hash(id).to_be_bytes());
        b.extend_from_slice(&version_word(version).to_be_bytes());
    }
    b
}

fn version_word(v: &str) -> u32 {
    let mut parts = v.split('.').map(|p| p.parse::<u32>().unwrap_or(0).min(255));
    let mut next = || parts.next().unwrap_or(0);
    next() << 16 | next() << 8 | next()
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests;
