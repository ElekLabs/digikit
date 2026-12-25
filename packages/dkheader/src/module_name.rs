//! The name in a `.dks`/`.dkm` header: which names the packer writes and the loader takes.

use crate::NAME_LEN;

/// The author no module has: the device settings under `fx/` are the FX routing's (`fx/route/<id>`, `fx/send/<id>`), and a module `fx/<x>` would file its keys among them.
const RESERVED_AUTHOR: &[u8] = b"fx/";

/// A name is 1 to `NAME_LEN - 1` bytes of `A-Z a-z 0-9 - _ . /` (the field ends with a NUL), not under the author `fx`. `~` is not in the set: it starts the settings keys of
/// the reserved owners.
pub fn valid_module_name(name: &[u8]) -> bool {
    !name.is_empty()
        && name.len() < NAME_LEN as usize
        && !name.starts_with(RESERVED_AUTHOR)
        && name
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b'/'))
}

#[cfg(test)]
mod tests;
