//! Whose setting it is, and the one rule that spells the key each store holds.
//!
//! - A **module** owns `<id>/<key>` in both scopes; its key holds no `/`.
//! - A **service** owns `<name>.<key>` in device scope alone (`lfo.shapes` is the service `lfo` with the key `shapes`). The name holds no `.` or `/`, the key no `/`.
//! - A **reserved** owner is one of a closed list that has both scopes, with a `~` id in the project and its own device spelling: the FX routing (`~fx` in the project,
//!   `fx/` on the device, so `fx/route/<module id>`) and the list of the user's bindings (`~b`, spelled `~b/` in both). Its key may hold `/`.
//!
//! Each kind has its own rule for a key, and the two that may be filed in a project (`<id>/<key>`) are checked by `dkrt_sdk::settings::filed_key`: a module's key holds no `/` or
//! `..`; a reserved owner's key holds module ids, which may hold both.
//!
//! No two owners spell one stored key. A module name never starts with `~` and its author is never `fx` (`dkheader::valid_module_name`, at pack and load).
//! On the device a service's key holds no `/` (all the others do), the first `.` ends its name, and it cannot start with `~`. The FX routing alone has keys under `fx/`, the
//! bindings alone under `~b/`, and a module's key holds no `/`, so the last `/` ends its id. In the project only modules and reserved owners have keys, and a reserved id
//! holds no `/`, so the first one ends it.
use crate::settings_scope::Scope;
use dkrt_sdk::settings::{filed_key, module_key, valid_key, KEY_MAX, RESERVED_OWNER};

/// The reserved owners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reserved {
    Fx,
    Bindings,
}

impl Reserved {
    const fn id(self) -> &'static [u8] {
        match self {
            Reserved::Fx => b"~fx",
            Reserved::Bindings => b"~b",
        }
    }

    const fn device_prefix(self) -> &'static [u8] {
        match self {
            Reserved::Fx => b"fx/",
            Reserved::Bindings => b"~b/",
        }
    }

    /// Byte by byte: a slice comparison compiles to a call of `memcmp`, which the runtime does not link.
    fn of_id(id: &[u8]) -> Option<Reserved> {
        [Reserved::Fx, Reserved::Bindings]
            .into_iter()
            .find(|r| r.id().len() == id.len() && r.id().iter().zip(id).all(|(a, b)| a == b))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind<'a> {
    Module(&'a [u8]),
    Service(&'a [u8]),
    Reserved(Reserved),
}

/// The owner of a setting. Build one with `module`, `service`, `fx`, `bindings` or `filed`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owner<'a>(Kind<'a>);

/// The kinds of `OwnerWire`.
const MODULE: u32 = 1;
const SERVICE: u32 = 2;
const RESERVED: u32 = 3;

/// `Owner` in the C shape of a service file's imports.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct OwnerWire {
    kind: u32,
    len: u32,
    name: *const u8,
}

impl OwnerWire {
    /// The owner it names, or `None` for a kind or a reserved id this runtime does not know.
    ///
    /// # Safety
    /// `name` points at `len` bytes that live as long as the result.
    pub unsafe fn owner<'a>(&self) -> Option<Owner<'a>> {
        let name = core::slice::from_raw_parts(self.name, self.len as usize);
        match self.kind {
            MODULE => Some(Owner::module(name)),
            SERVICE => Some(Owner::service(name)),
            RESERVED => Reserved::of_id(name).map(|r| Owner(Kind::Reserved(r))),
            _ => None,
        }
    }
}

impl<'a> Owner<'a> {
    /// A module by its id (its name in the module header).
    pub const fn module(id: &'a [u8]) -> Owner<'a> {
        Owner(Kind::Module(id))
    }

    /// A service, by its name.
    pub const fn service(name: &'a [u8]) -> Owner<'a> {
        Owner(Kind::Service(name))
    }

    /// The FX routing: the route and send amounts of each effect.
    pub const fn fx() -> Owner<'static> {
        Owner(Kind::Reserved(Reserved::Fx))
    }

    /// The list of the user's bindings.
    pub const fn bindings() -> Owner<'static> {
        Owner(Kind::Reserved(Reserved::Bindings))
    }

    /// The owner of the values a project files under `id`: a module's, or a reserved one's. `None` for a `~` id this runtime does not know.
    pub fn filed(id: &'a [u8]) -> Option<Owner<'a>> {
        match id.first() {
            Some(&RESERVED_OWNER) => Reserved::of_id(id).map(|r| Owner(Kind::Reserved(r))),
            _ => Some(Owner::module(id)),
        }
    }

    pub fn wire(&self) -> OwnerWire {
        let (kind, name) = match self.0 {
            Kind::Module(id) => (MODULE, id),
            Kind::Service(name) => (SERVICE, name),
            Kind::Reserved(r) => (RESERVED, r.id()),
        };
        OwnerWire {
            kind,
            len: name.len() as u32,
            name: name.as_ptr(),
        }
    }

    pub const fn allows(&self, scope: Scope) -> bool {
        match scope {
            Scope::Device => true,
            Scope::Project => !matches!(self.0, Kind::Service(_)),
        }
    }

    /// The id the project layer files the setting under (`<id>/<key>`). A service has none.
    pub const fn project_id(&self) -> Option<&'a [u8]> {
        match self.0 {
            Kind::Module(id) => Some(id),
            Kind::Service(_) => None,
            Kind::Reserved(r) => Some(r.id()),
        }
    }

    /// The key as the device record stores it, written into `out`: its length, or `None` for a key, an id or a name the rules refuse. A key that one scope refuses the
    /// other refuses too: a reserved owner's is checked in its longer project spelling.
    pub fn stored_key(&self, key: &[u8], out: &mut [u8; KEY_MAX]) -> Option<usize> {
        match self.0 {
            Kind::Module(id) => {
                if id.first() == Some(&RESERVED_OWNER) {
                    return None;
                }
                module_key(id, key, out)
            }
            Kind::Service(name) => {
                let bad = |c: &u8| matches!(*c, b'/' | b'.' | RESERVED_OWNER);
                if name.is_empty() || name.iter().any(bad) || key.is_empty() || key.contains(&b'/')
                {
                    return None;
                }
                let n = spell(name, b".", key, out)?;
                valid_key(&out[..n]).then_some(n)
            }
            Kind::Reserved(r) => {
                filed_key(r.id(), key, out)?;
                spell(r.device_prefix(), b"", key, out)
            }
        }
    }
}

/// `a`, `b` and `c` one after the other in `out`: the length, or `None` when they do not fit.
fn spell(a: &[u8], b: &[u8], c: &[u8], out: &mut [u8; KEY_MAX]) -> Option<usize> {
    let mut n = 0;
    for part in [a, b, c] {
        out.get_mut(n..n + part.len())?.copy_from_slice(part);
        n += part.len();
    }
    Some(n)
}

#[cfg(test)]
mod tests;
