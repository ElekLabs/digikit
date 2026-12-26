//! `ModuleShortcuts`: the actions and the default bindings of a module, read from the built image at pack time (docs/plans/shortcuts.md 8.8, 8.8b). No firmware and no running
//! code: the module exports `dk_module_actions`, `dk_module_actions_count`, `dk_module_bindings` and `dk_module_bindings_count` (sdk/include/dk/platform), and this reads
//! the const data and its relocations the way `module_record` (dkm.rs) reads `dk_module`.
//!
//! The strings of an entry are `.rodata`: each pointer word carries a base-relative relocation and holds the string's image offset. A callback is a base-relative relocation to a
//! function of the image. The header carries only the four exports of the two tables (`exports()`); the directory in the system package reads the tables and the callbacks from the loaded module.

mod action_decl;
mod binding_decl;
mod table_sizes;

pub use action_decl::{ActionDecl, Trigger};
pub use binding_decl::{BindingDecl, Source};
pub use table_sizes::TableSizes;

use crate::error::*;
use crate::image_reader::ImageReader;
use action_decl::ACTION_ENTRY_BYTES;
use binding_decl::BINDING_ENTRY_BYTES;
use module_tables::{Entry, Table, TableFault};

/// Most actions a module declares (`[limits.module_shortcuts] module_actions` of sdk/decl).
pub const MAX_ACTIONS: u32 = dkrt_sdk::shortcuts::MODULE_ACTIONS;
/// Most default bindings a module declares (`[limits.module_shortcuts] module_bindings`).
pub const MAX_BINDINGS: u32 = dkrt_sdk::shortcuts::MODULE_BINDINGS;
/// The export that `dk_module_bindings` replaced: a module that still has it is refused, with the new name.
const REPLACED_TABLE: &str = "dk_module_key_bindings";
/// Largest entry stride read: a later version appends fields, and `size` tells how many.
const MAX_STRIDE: u32 = 256;

/// The service whose input the key bindings need (a hard need: the module does not load without it).
pub const INPUT_SERVICE: &str = "shortcuts";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModuleShortcuts {
    actions: Vec<ActionDecl>,
    bindings: Vec<BindingDecl>,
    exports: Vec<(u32, u32)>,
}

/// One exported table: its symbols and what a version 1 entry takes.
struct Exported {
    table: &'static str,
    count: &'static str,
    entry: u32,
    max: u32,
}

const ACTIONS: Exported = Exported {
    table: "dk_module_actions",
    count: "dk_module_actions_count",
    entry: ACTION_ENTRY_BYTES,
    max: MAX_ACTIONS,
};
const BINDINGS: Exported = Exported {
    table: "dk_module_bindings",
    count: "dk_module_bindings_count",
    entry: BINDING_ENTRY_BYTES,
    max: MAX_BINDINGS,
};

impl ModuleShortcuts {
    /// Reads both tables of the module. `relocs` are the module's relocations (image offset, kind) and `symbol` gives the image offset of a global symbol. A module with neither
    /// table has an empty result; a binding that names an action the module does not declare is refused. With the sizes of an object ([`TableSizes::Object`]), a count whose
    /// entries do not cover the table symbol exactly is refused.
    pub fn extract(
        image: &[u8],
        relocs: &[(u32, u32)],
        symbol: &dyn Fn(&str) -> Result<Option<u32>>,
        sizes: TableSizes,
    ) -> Result<ModuleShortcuts> {
        if symbol(REPLACED_TABLE)?.is_some() {
            return Err(err!(
                "{REPLACED_TABLE} is replaced by {}: declare dk_binding_def entries (<dk/platform/bindings.h>) with .source = DK_SOURCE_KEY and .code.key",
                BINDINGS.table
            ));
        }
        let r = ImageReader::new(image, relocs);
        let actions = entries(&r, symbol, &sizes, &ACTIONS, ActionDecl::read)?;
        let bindings = entries(&r, symbol, &sizes, &BINDINGS, BindingDecl::read)?;
        // the header and the runtime name an action by the hash of its id, so two ids with one hash are as bad as one id twice
        for (i, a) in actions.iter().enumerate() {
            for b in &actions[..i] {
                if b.id() == a.id() {
                    return Err(err!("action {:?} is declared twice", a.id()));
                }
                if dkheader::name_hash(b.id()) == dkheader::name_hash(a.id()) {
                    return Err(err!(
                        "actions {:?} and {:?} have the same id hash: rename one",
                        b.id(),
                        a.id()
                    ));
                }
            }
        }
        for b in &bindings {
            if !actions.iter().any(|a| a.id() == b.target()) {
                return Err(err!(
                    "a binding names action {:?}, which dk_module_actions does not declare",
                    b.target()
                ));
            }
        }
        let mut exports = vec![];
        for (e, n) in [(&ACTIONS, actions.len()), (&BINDINGS, bindings.len())] {
            if n == 0 {
                continue;
            }
            for name in [e.table, e.count] {
                // `entries` read both symbols, so they are defined
                let at = symbol(name)?.ok_or_else(|| err!("{name} is not defined"))?;
                exports.push((dkheader::name_hash(name), at));
            }
        }
        Ok(ModuleShortcuts {
            actions,
            bindings,
            exports,
        })
    }

    /// The EXPORTS items of the tables: (name hash, image offset) of each table and its count, with no flag bits. A table that is absent or has no entries gives none.
    pub fn exports(&self) -> &[(u32, u32)] {
        &self.exports
    }

    pub fn actions(&self) -> &[ActionDecl] {
        &self.actions
    }

    pub fn bindings(&self) -> &[BindingDecl] {
        &self.bindings
    }

    pub fn is_empty(&self) -> bool {
        self.actions.is_empty() && self.bindings.is_empty()
    }

    /// The need the table puts on the module: a hard one on the input service when a default binding has a key as its source. Actions alone need no service, and a MIDI source waits for
    /// a service that reads it without making the module need one.
    pub fn input_need(&self) -> Option<dkheader::Need> {
        self.bindings
            .iter()
            .any(|b| b.keys().is_some())
            .then(|| dkheader::Need {
                service: dkheader::name_hash(INPUT_SERVICE),
                min_version: 0,
                hard: true,
            })
    }
}

/// The entries of one exported table: both symbols or neither, a count within the limit, a stride the first entry's `size` gives, the table inside the image.
fn entries<T>(
    r: &ImageReader,
    symbol: &dyn Fn(&str) -> Result<Option<u32>>,
    sizes: &TableSizes,
    e: &Exported,
    read: fn(&ImageReader, u32) -> Result<T>,
) -> Result<Vec<T>> {
    let (table, count) = (symbol(e.table)?, symbol(e.count)?);
    let (table, count) = match (table, count) {
        (None, None) => return Ok(vec![]),
        (Some(t), Some(c)) => (t, c),
        _ => return Err(err!("{} and {} must be defined together", e.table, e.count)),
    };
    // the rules of a packer on top of the reader's: a stride it could not have written, and a count that is stale
    let judge = |stride: u32, n: u32| -> Result<()> {
        if stride < e.entry || !stride.is_multiple_of(4) || stride > MAX_STRIDE {
            return Err(err!(
                "{}[0].size = {stride}: an entry has at least {} bytes, a multiple of 4, at most {MAX_STRIDE}",
                e.table,
                e.entry
            ));
        }
        // the count is a number the module wrote beside the table: the table must be as long as it says, or the count is stale
        let TableSizes::Object(size) = sizes else {
            return Ok(());
        };
        let Some(bytes) = size(e.table) else {
            return Err(err!(
                "{} has no size in the object, so {} cannot be checked against it: rebuild the object (`mise run module:build`); a table written in assembly needs a `.size` directive",
                e.table,
                e.count
            ));
        };
        if u64::from(bytes) != u64::from(n) * u64::from(stride) {
            return Err(err!(
                "{} is {n} but {} is {bytes} bytes, {} entries of {stride}: write the count as `sizeof {} / sizeof {}[0]`",
                e.count,
                e.table,
                u64::from(bytes) / u64::from(stride),
                e.table,
                e.table
            ));
        }
        Ok(())
    };
    let found =
        Table::read(r.memory(), table, count, e.max, judge).map_err(|fault| match fault {
            TableFault::Count(f) => ImageReader::refusal(f, e.count),
            TableFault::OverLimit(n) => {
                err!("{} is {n}: a module has {} at most", e.count, e.max)
            }
            TableFault::Size(f) => ImageReader::refusal(f, &format!("{}[0].size", e.table)),
            TableFault::Refused(refusal) => refusal,
            TableFault::NotWhole => err!("{} runs past the loaded image", e.table),
        })?;
    (0..found.count())
        .map(|i| {
            let (expected, at) = (found.entry(i).size(), found.entry(i).at());
            let size = Entry::read(r.memory(), at)
                .map_err(|f| ImageReader::refusal(f, &format!("{}[{i}].size", e.table)))?
                .size();
            if size != expected {
                return Err(err!(
                    "{}[{i}].size = {size}, not the {expected} of the first entry",
                    e.table
                ));
            }
            read(r, at)
        })
        .collect()
}

#[cfg(test)]
mod tests;
