//! The name in a `.dks`/`.dkm` header: which names the packer writes and the loader takes.

use crate::{NAME_LEN, RESERVED_MODULE_AUTHORS, RESERVED_MODULE_NAMES};

/// A name is 1 to `NAME_LEN - 1` bytes of `A-Z a-z 0-9 - _ . /` (the field ends with a NUL). `~` is not in the set: it starts the settings keys of the reserved
/// owners. A module stores its settings as `<name>/<key>`, so the names and authors that would file them among digikit's own keys are refused too
/// (`[limits.format] reserved_module_names` and `reserved_module_authors` of sdk/decl).
pub fn valid_module_name(name: &[u8]) -> bool {
    !name.is_empty()
        && name.len() < NAME_LEN as usize
        && !reserved_module_name(name)
        && name
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b'/'))
}

/// Byte by byte: a slice comparison compiles to a call of `memcmp`, which the runtime does not link.
fn among(part: &[u8], words: &[&str]) -> bool {
    words
        .iter()
        .any(|w| w.len() == part.len() && w.bytes().zip(part).all(|(a, b)| a == *b))
}

/// Whether `name` is one digikit keeps for itself, whatever its characters: the refusal then says `RESERVED_MODULE_ADVICE`.
pub fn reserved_module_name(name: &[u8]) -> bool {
    let author = name
        .iter()
        .position(|c| *c == b'/')
        .and_then(|at| name.get(..at));
    among(name, RESERVED_MODULE_NAMES) || author.is_some_and(|a| among(a, RESERVED_MODULE_AUTHORS))
}

#[cfg(test)]
mod tests;
