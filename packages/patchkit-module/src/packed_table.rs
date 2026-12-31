//! [`PackedTable`]: a table a content module exports (an array and its `_count` word), found in the built image at pack time and judged by the rules of the packer, on top of what
//! `module-tables` reads: both symbols or neither, a count within the limit, the stride the first entry's `size` gives (the same in every entry), an even address, and with the sizes of
//! an object a count that agrees with the table symbol.

use crate::error::*;
use crate::image_reader::ImageReader;
use crate::module_shortcuts::TableSizes;
use module_tables::{Entry, RecordSizes, Table, TableFault};

/// Largest entry stride read: a later version appends fields, and `size` tells how many.
const MAX_STRIDE: u32 = 256;

/// The entry sizes a table takes.
pub(crate) enum EntrySizes {
    /// The first version's size or more, up to `MAX_STRIDE`.
    AtLeast(u32),
    /// Only the sizes that an SDK gave out, as the loader takes them.
    GivenOut(RecordSizes),
}

impl EntrySizes {
    fn take(&self, stride: u32) -> bool {
        match self {
            Self::AtLeast(least) => {
                stride >= *least && stride.is_multiple_of(4) && stride <= MAX_STRIDE
            }
            Self::GivenOut(sizes) => sizes.has(stride),
        }
    }

    /// What a refusal says an entry has.
    fn says(&self) -> String {
        match self {
            Self::AtLeast(least) => {
                format!("at least {least} bytes, a multiple of 4, at most {MAX_STRIDE}")
            }
            Self::GivenOut(sizes) => {
                let sizes: Vec<String> = sizes.all().iter().map(u32::to_string).collect();
                format!("{} bytes", sizes.join(" or "))
            }
        }
    }
}

/// One exported table: its symbols, the entry sizes it takes and the most entries a module may have.
pub(crate) struct PackedTable {
    pub(crate) table: &'static str,
    pub(crate) count: &'static str,
    pub(crate) entry: EntrySizes,
    pub(crate) max: u32,
}

impl PackedTable {
    /// The table in the image; [`Table::NONE`] when the module has neither symbol or the count is 0.
    pub(crate) fn find(
        &self,
        r: &ImageReader,
        symbol: &dyn Fn(&str) -> Result<Option<u32>>,
        sizes: &TableSizes,
    ) -> Result<Table> {
        let (table, count) = match (symbol(self.table)?, symbol(self.count)?) {
            (None, None) => return Ok(Table::NONE),
            (Some(t), Some(c)) => (t, c),
            _ => {
                return Err(err!(
                    "{} and {} must be defined together",
                    self.table,
                    self.count
                ));
            }
        };
        // the loader reads a word at an even address only, so such a module would not load
        for (name, at) in [(self.table, table), (self.count, count)] {
            if at % 2 != 0 {
                return Err(err!(
                    "{name} is at an odd address: the device cannot read it"
                ));
            }
        }
        // the rules of a packer on top of the reader's: a stride it could not have written, and a count that is stale
        let judge = |stride: u32, n: u32| -> Result<()> {
            if !self.entry.take(stride) {
                return Err(err!(
                    "{}[0].size = {stride}: an entry has {}",
                    self.table,
                    self.entry.says()
                ));
            }
            // the count is a number the module wrote beside the table: the table must be as long as it says, or the count is stale
            let TableSizes::Object(size) = sizes else {
                return Ok(());
            };
            let Some(bytes) = size(self.table) else {
                return Err(err!(
                    "{} has no size in the object, so {} cannot be checked against it: rebuild the object (`mise run module:build`); a table written in assembly needs a `.size` directive",
                    self.table,
                    self.count
                ));
            };
            if u64::from(bytes) != u64::from(n) * u64::from(stride) {
                return Err(err!(
                    "{} is {n} but {} is {bytes} bytes, {} entries of {stride}: write the count as `sizeof {} / sizeof {}[0]`",
                    self.count,
                    self.table,
                    u64::from(bytes) / u64::from(stride),
                    self.table,
                    self.table
                ));
            }
            Ok(())
        };
        let found =
            Table::read(r.memory(), table, count, self.max, judge).map_err(
                |fault| match fault {
                    TableFault::Count(f) => ImageReader::refusal(f, self.count),
                    TableFault::OverLimit(n) => {
                        err!("{} is {n}: a module has {} at most", self.count, self.max)
                    }
                    TableFault::Size(f) => {
                        ImageReader::refusal(f, &format!("{}[0].size", self.table))
                    }
                    TableFault::Refused(refusal) => refusal,
                    TableFault::NotWhole => err!("{} runs past the loaded image", self.table),
                },
            )?;
        for i in 0..found.count() {
            let (stride, at) = (found.entry(i).size(), found.entry(i).at());
            let size = Entry::read(r.memory(), at)
                .map_err(|f| ImageReader::refusal(f, &format!("{}[{i}].size", self.table)))?
                .size();
            if size != stride {
                return Err(err!(
                    "{}[{i}].size = {size}, not the {stride} of the first entry",
                    self.table
                ));
            }
        }
        Ok(found)
    }

    /// The `EXPORTS` items of the table and its count: (name hash, image offset).
    pub(crate) fn exports(
        &self,
        symbol: &dyn Fn(&str) -> Result<Option<u32>>,
    ) -> Result<[(u32, u32); 2]> {
        let item = |name: &str| {
            let at = symbol(name)?.ok_or_else(|| err!("{name} is not defined"))?;
            Ok::<_, Error>((dkheader::name_hash(name), at))
        };
        Ok([item(self.table)?, item(self.count)?])
    }
}
