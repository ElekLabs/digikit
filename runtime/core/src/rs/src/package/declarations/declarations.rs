//! [`Declarations`]: the checked view of each loaded module's declaration tables (`module_tables::Parts` of its placed `ModuleDeclaration`), by module record. It holds no entry and no text: an entry is read from
//! the module's image when it is asked for, so nothing may ask after `withdraw`. Two owners keep that: the loader withdraws a record before it frees the record's block, and the
//! declarations are the UI task's alone, so no read is under way when `withdraw` runs.

use dkrt_abi::PROVIDER_BASE;
use module_tables::Parts;

pub(super) struct Declarations {
    held: [Option<Parts>; PROVIDER_BASE],
}

impl Declarations {
    pub(super) const fn new() -> Declarations {
        Declarations {
            held: [None; PROVIDER_BASE],
        }
    }

    /// What the module in record `rec` declares from now on; `None` for a module without tables. A record past the modules holds nothing.
    pub(super) fn hold(&mut self, rec: usize, declaration: Option<Parts>) {
        if let Some(slot) = self.held.get_mut(rec) {
            *slot = declaration;
        }
    }

    pub(super) fn withdraw(&mut self, rec: usize) {
        self.hold(rec, None);
    }

    pub(super) fn of(&self, rec: usize) -> Option<Parts> {
        *self.held.get(rec)?
    }
}
