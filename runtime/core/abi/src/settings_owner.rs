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
//! No two owners spell one stored key. A module name never starts with `~`, is never `dk` (the runtime's `dk/fault`) or `fx` (the FX routing's `fx/`), and its
//! author is never `fx` (`dkheader::valid_module_name`, at pack and load).
//! On the device a service's key holds no `/` (all the others do), the first `.` ends its name, and it cannot start with `~`. The FX routing alone has keys under `fx/`, the
//! bindings alone under `~b/`, and a module's key holds no `/`, so the last `/` ends its id. In the project only modules and reserved owners have keys, and a reserved id
//! holds no `/`, so the first one ends it.
use crate::settings_scope::Scope;
use core::marker::PhantomData;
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

/// The codes of `Owner::kind`.
const MODULE: u32 = 1;
const SERVICE: u32 = 2;
const RESERVED: u32 = 3;

/// The owner of a setting. It is the record a service file passes to the runtime by pointer, so a service keeps the ones it uses as constants. Build one with `module`, `service`,
/// `filed`, `FX` or `BINDINGS`. A record with a kind or a reserved id this runtime does not know owns nothing: every call refuses it.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Owner<'a> {
    kind: u32,
    len: u32,
    name: *const u8,
    _name: PhantomData<&'a [u8]>,
}

impl PartialEq for Owner<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.kind() == other.kind()
    }
}

impl Eq for Owner<'_> {}

impl core::fmt::Debug for Owner<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.kind().fmt(f)
    }
}

impl<'a> Owner<'a> {
    /// The FX routing: the route and send amounts of each effect.
    pub const FX: Owner<'static> = Owner::of(RESERVED, Reserved::Fx.id());

    /// The list of the user's bindings.
    pub const BINDINGS: Owner<'static> = Owner::of(RESERVED, Reserved::Bindings.id());

    const fn of(kind: u32, name: &'a [u8]) -> Owner<'a> {
        Owner {
            kind,
            len: name.len() as u32,
            name: name.as_ptr(),
            _name: PhantomData,
        }
    }

    /// A module by its id (its name in the module header).
    pub const fn module(id: &'a [u8]) -> Owner<'a> {
        Owner::of(MODULE, id)
    }

    /// A service, by its name.
    pub const fn service(name: &'a [u8]) -> Owner<'a> {
        Owner::of(SERVICE, name)
    }

    /// The owner of the values a project files under `id`: a module's, or a reserved one's. `None` for a `~` id this runtime does not know.
    pub fn filed(id: &'a [u8]) -> Option<Owner<'a>> {
        match id.first() {
            Some(&RESERVED_OWNER) => Reserved::of_id(id).map(|r| Owner::of(RESERVED, r.id())),
            _ => Some(Owner::module(id)),
        }
    }

    fn kind(&self) -> Option<Kind<'a>> {
        // SAFETY: `name` and `len` are the slice a constructor took, for `'a`; a service file's record is one of its own constants
        let name = unsafe { core::slice::from_raw_parts(self.name, self.len as usize) };
        match self.kind {
            MODULE => Some(Kind::Module(name)),
            SERVICE => Some(Kind::Service(name)),
            RESERVED => Reserved::of_id(name).map(Kind::Reserved),
            _ => None,
        }
    }

    pub fn allows(&self, scope: Scope) -> bool {
        !matches!(
            (self.kind(), scope),
            (None, _) | (Some(Kind::Service(_)), Scope::Project)
        )
    }

    /// The id the project layer files the setting under (`<id>/<key>`). A service has none.
    pub fn project_id(&self) -> Option<&'a [u8]> {
        match self.kind()? {
            Kind::Module(id) => Some(id),
            Kind::Service(_) => None,
            Kind::Reserved(r) => Some(r.id()),
        }
    }

    /// The key as the device record stores it, written into `out`: its length, or `None` for a key, an id or a name the rules refuse. A key that one scope refuses the
    /// other refuses too: a reserved owner's is checked in its longer project spelling.
    pub fn stored_key(&self, key: &[u8], out: &mut [u8; KEY_MAX]) -> Option<usize> {
        match self.kind()? {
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
