//! Which numbers are the keys of a key binding: a hold key and a press key or key group (`<dk/shared/keys.h>`). The one rule for the packer, the loader and the user's saved keys.

use crate::keys;

/// The first number of the key groups (`DK_KEYGROUP_BASE`): group `i` of `[keys] groups` is `KEY_GROUP_BASE + i + 1`, and a logical key is below it.
pub const KEY_GROUP_BASE: u32 = 0x100;

/// Is `press` a key group? An action takes a group or one key, as its module's default binding does.
pub const fn is_group(press: u16) -> bool {
    press as u32 > KEY_GROUP_BASE
}

/// What is wrong with a pair of keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyFault {
    /// The hold is neither 0 (no hold) nor a logical key.
    Hold,
    /// The press is neither a logical key nor a key group.
    Press,
    /// The hold key is also the press key.
    Same,
}

/// Judge the keys of a binding. A hold of 0 is no hold.
pub const fn check(hold: u16, press: u16) -> Result<(), KeyFault> {
    let (h, p) = (hold as u32, press as u32);
    if h > keys::COUNT {
        return Err(KeyFault::Hold);
    }
    let key = p >= 1 && p <= keys::COUNT;
    let group = p > KEY_GROUP_BASE && p <= KEY_GROUP_BASE + keys::GROUPS;
    if !key && !group {
        return Err(KeyFault::Press);
    }
    if h == p {
        return Err(KeyFault::Same);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
