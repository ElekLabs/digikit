//! The name in a `.dks`/`.dkm` header: which names the packer writes and the loader takes.

use crate::NAME_LEN;

/// A name is 1 to `NAME_LEN - 1` bytes of `A-Z a-z 0-9 - _ . /` (the field ends with a NUL). `~` is not in the set: it starts the settings keys of the bindings.
pub fn valid_module_name(name: &[u8]) -> bool {
    !name.is_empty()
        && name.len() < NAME_LEN as usize
        && name
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b'/'))
}
