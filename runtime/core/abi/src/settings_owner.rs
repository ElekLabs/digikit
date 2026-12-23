//! Whose setting it is, and the one rule that spells the key the settings record stores.
//!
//! - A **module** owns `<id>/<key>`; a key holds no `/` and no `..`, so one module cannot reach another's keys.
//! - A **service** (and the runtime) owns what starts with its prefix: `<prefix><key>`. A service is in device scope only. The prefix is the one it uses today
//!   (`lfo.shapes` is the prefix `""` with that key), so no saved key changes.
//! - The **bindings** own the list of the user's key and control bindings, in either scope. They are spelled as a module with the id `~b`: no module id and no service prefix
//!   starts with `~`, so no key of theirs can be taken.
use crate::settings_scope::Scope;
use dkrt_sdk::settings::{module_key, KEY_MAX};

/// The id the bindings use as a module would; nothing else starts with this byte.
pub const BINDINGS_ID: &[u8] = b"~b";
const RESERVED: u8 = b'~';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Module,
    Service,
    Bindings,
}

/// The owner of a setting: a module, a service or the bindings. Build one with `module`, `service` or `bindings`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owner<'a> {
    kind: Kind,
    name: &'a [u8],
}

impl<'a> Owner<'a> {
    /// A module by its id (its name in the module header).
    pub const fn module(id: &'a [u8]) -> Owner<'a> {
        Owner {
            kind: Kind::Module,
            name: id,
        }
    }

    /// A service or the runtime, by the prefix of its keys.
    pub const fn service(prefix: &'a [u8]) -> Owner<'a> {
        Owner {
            kind: Kind::Service,
            name: prefix,
        }
    }

    /// The list of the user's bindings.
    pub const fn bindings() -> Owner<'static> {
        Owner {
            kind: Kind::Bindings,
            name: BINDINGS_ID,
        }
    }

    /// Does the owner have a project value? A service does not: its settings are the device's.
    pub const fn has_project_scope(&self) -> bool {
        !matches!(self.kind, Kind::Service)
    }

    pub const fn allows(&self, scope: Scope) -> bool {
        match scope {
            Scope::Device => true,
            Scope::Project => self.has_project_scope(),
        }
    }

    /// The id the project layer files the setting under (`<id>/<key>`): the module's id. A service has none.
    pub const fn project_id(&self) -> Option<&'a [u8]> {
        match self.kind {
            Kind::Service => None,
            _ => Some(self.name),
        }
    }

    /// The key as the record stores it, written into `out`: its length, or `None` for a key or an id the rules refuse. A module's or a service's name never starts with `~`.
    pub fn stored_key(&self, key: &[u8], out: &mut [u8; KEY_MAX]) -> Option<usize> {
        match self.kind {
            Kind::Module if self.name.first() == Some(&RESERVED) => None,
            Kind::Module | Kind::Bindings => module_key(self.name, key, out),
            Kind::Service => {
                if self.name.first() == Some(&RESERVED) || self.name.len() + key.len() > KEY_MAX {
                    return None;
                }
                out[..self.name.len()].copy_from_slice(self.name);
                out[self.name.len()..self.name.len() + key.len()].copy_from_slice(key);
                Some(self.name.len() + key.len())
            }
        }
    }
}

#[cfg(test)]
mod tests;
