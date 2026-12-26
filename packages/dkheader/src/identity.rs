//! The `IDENTITY` entry: what a content module is, written by `patchkit pack` from the `[module]` table of its `module.toml`, so the DIGIKIT menu and the host tools
//! read it from the header without loading the module. The module's version is not repeated here: the file header holds it (`H_VERSION`).
//!
//! `IDENTITY` (tag 21; 20 bytes, one item): u8 type ([`module_type`], the contract of the module), u8 category ([`category`], the display group), u16 0, 16 bytes author (printable
//! ASCII, NUL padded, at least one character and the NUL: `MODULE_AUTHOR_BYTES`). Only a module (role 0) carries it. Both enums are declared once, in `sdk/decl`
//! (`[[limits.format.module_type]]`, `[[limits.format.module_category]]`), and generated into `gen_limits.rs`.
//!
//! `NAME` (tag 22; 20 bytes, one item: `MODULE_DISPLAY_NAME_BYTES`) is the module's `[module] name`, the text a person reads: printable ASCII, NUL padded, at least one character
//! and the NUL. It is an entry of its own, so that a file packed before it still reads; that file has no name and the menu shows its file name. A reader older than the tag refuses
//! the file (`HeaderError::Tag`), and the runtime word of a packed module (`module_exports` of `sdk/decl/version.toml`) makes an older runtime refuse it first.
//!
//! A file packed before this entry has none; [`Identity::inferred`] gives it the identity its claims suggest. That fallback is the one place of the inference and is removed
//! one release after every shipped module is repacked.

use crate::{
    category, module_type, table::tag, Needs, PackageHeader, MODULE_AUTHOR_BYTES,
    MODULE_DISPLAY_NAME_BYTES,
};

/// Bytes of the `IDENTITY` item.
pub const IDENTITY_BYTES: usize = 20;
/// Bytes of the author field.
pub const AUTHOR_BYTES: usize = MODULE_AUTHOR_BYTES as usize;

/// Bytes of the `NAME` item.
pub const DISPLAY_NAME_BYTES: usize = MODULE_DISPLAY_NAME_BYTES as usize;

/// One `NAME` item: the name of a module as a person reads it. The default is the empty field of a file without one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DisplayName([u8; DISPLAY_NAME_BYTES]);

impl DisplayName {
    /// 1 to `DISPLAY_NAME_BYTES - 1` printable characters (space to tilde); `None` for any other.
    pub fn new(name: &str) -> Option<DisplayName> {
        let b = name.as_bytes();
        let mut field = [0u8; DISPLAY_NAME_BYTES];
        field.get_mut(..b.len())?.copy_from_slice(b);
        // a NUL inside the text would end it early: `read` sees bytes after it
        let n = DisplayName::read(&field)?;
        (n.text().len() == b.len()).then_some(n)
    }

    /// Reads an item; `None` for a short slice, an empty or unended name, or a byte that is not printable.
    pub fn read(b: &[u8]) -> Option<DisplayName> {
        let field: [u8; DISPLAY_NAME_BYTES] = b.get(..DISPLAY_NAME_BYTES)?.try_into().ok()?;
        let n = field.iter().position(|c| *c == 0)?;
        (n != 0
            && field[..n].iter().all(|c| (0x20..=0x7e).contains(c))
            && field[n..].iter().all(|c| *c == 0))
        .then_some(DisplayName(field))
    }

    /// The NUL padded field the scan entry copies.
    pub fn field(&self) -> &[u8; DISPLAY_NAME_BYTES] {
        &self.0
    }

    /// The name.
    pub fn text(&self) -> &str {
        let n = self.0.iter().position(|c| *c == 0).unwrap_or(0);
        core::str::from_utf8(&self.0[..n]).unwrap_or("")
    }

    pub(crate) fn write(&self, out: &mut [u8]) {
        out[..DISPLAY_NAME_BYTES].copy_from_slice(&self.0);
    }
}

/// The type named by `[module] type`; `None` for a name `sdk/decl` does not list ([`module_type::NAMES`]).
pub fn type_of(name: &str) -> Option<u8> {
    module_type::NAMES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, v)| *v)
}

/// The category named by `[module] category`; `None` for a name `sdk/decl` does not list ([`category::NAMES`]).
pub fn category_of(name: &str) -> Option<u8> {
    category::NAMES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, v)| *v)
}

/// One `IDENTITY` item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    kind: u8,
    category: u8,
    author: [u8; AUTHOR_BYTES],
}

impl Identity {
    /// `kind` is a [`module_type`] value, `category` a [`category`] value, `author` 1 to 15 printable characters (space to tilde); `None` for any other.
    pub fn new(kind: u8, category: u8, author: &str) -> Option<Identity> {
        let b = author.as_bytes();
        if b.is_empty() || b.len() >= AUTHOR_BYTES {
            return None;
        }
        let mut field = [0u8; AUTHOR_BYTES];
        field[..b.len()].copy_from_slice(b);
        let id = Identity {
            kind,
            category,
            author: field,
        };
        id.valid().then_some(id)
    }

    fn valid(&self) -> bool {
        let Some(n) = self.author.iter().position(|c| *c == 0) else {
            return false;
        };
        module_type::NAMES.iter().any(|(_, v)| *v == self.kind)
            && category::NAMES.iter().any(|(_, v)| *v == self.category)
            && n != 0
            && self.author[..n].iter().all(|c| (0x20..=0x7e).contains(c))
            && self.author[n..].iter().all(|c| *c == 0)
    }

    /// The identity of a file with no `IDENTITY` entry, from what it claims: effect slots make an effect, machine rows a machine, anything else a tool; the category follows the type
    /// and the author is empty. An LFO shape pack is not inferred: its claims are none (its shapes are `KEYS` records of the lfo service, which the scan does not read), so no claim tells it from a tool,
    /// and the one shipped pack is repacked with the entry. REMOVE one release after every shipped module carries the entry (docs/plans/extensibility.md, the module menu).
    pub fn inferred(needs: &Needs) -> Identity {
        let claims = |pool: (u32, u32)| {
            needs
                .claims()
                .iter()
                .any(|c| (c.owner, c.resource) == pool && c.count != 0)
        };
        let (kind, category) = if claims(crate::POOL_FX_SLOTS) {
            (module_type::FX, category::FX)
        } else if claims(crate::POOL_MACHINE_ROWS) {
            (module_type::MACHINE, category::MACHINES)
        } else {
            (module_type::TOOL, category::TOOLS)
        };
        Identity {
            kind,
            category,
            author: [0; AUTHOR_BYTES],
        }
    }

    /// The module type ([`module_type`]).
    pub fn kind(&self) -> u8 {
        self.kind
    }
    /// The display category ([`category`]).
    pub fn category(&self) -> u8 {
        self.category
    }
    /// The author as the 16-byte NUL padded field the scan entry copies.
    pub fn author_field(&self) -> &[u8; AUTHOR_BYTES] {
        &self.author
    }
    /// The author text.
    pub fn author(&self) -> &str {
        let n = self.author.iter().position(|c| *c == 0).unwrap_or(0);
        core::str::from_utf8(&self.author[..n]).unwrap_or("")
    }

    /// Writes the item into the first `IDENTITY_BYTES` of `out`.
    pub(crate) fn write(&self, out: &mut [u8]) {
        out[0] = self.kind;
        out[1] = self.category;
        out[2..4].fill(0);
        out[4..IDENTITY_BYTES].copy_from_slice(&self.author);
    }

    /// Reads an item; `None` for a short slice, an unknown type or category, a non printable author or a nonzero reserved half word.
    pub fn read(b: &[u8]) -> Option<Identity> {
        let b: &[u8; IDENTITY_BYTES] = b.get(..IDENTITY_BYTES)?.try_into().ok()?;
        let id = Identity {
            kind: b[0],
            category: b[1],
            author: b[4..].try_into().ok()?,
        };
        (id.valid() && b[2] == 0 && b[3] == 0).then_some(id)
    }
}

/// Whether the item at `g` of an `IDENTITY` entry body is valid (the table's check at `parse`).
pub(crate) fn item_ok(body: &[u8], g: usize) -> bool {
    Identity::read(&body[g..g + IDENTITY_BYTES]).is_some()
}

impl PackageHeader<'_> {
    /// The `IDENTITY` item; `None` when the file has none (an older packer: see [`Identity::inferred`]).
    pub fn identity(&self) -> Option<Identity> {
        let (_, b) = self.entry(tag::IDENTITY)?;
        Identity::read(b)
    }

    /// The `NAME` item; `None` when the file has none (packed before the entry).
    pub fn display_name(&self) -> Option<DisplayName> {
        let (_, b) = self.entry(tag::NAME)?;
        DisplayName::read(b)
    }
}

#[cfg(test)]
mod tests;
