//! `KeyBindingDecl`: one `dk_key_binding_def` of a module (sdk/include/dk/platform/key_bindings.h), read from the image and checked.

use crate::error::*;
use crate::image_reader::ImageReader;
use crate::sdkgen::{KEY_GROUP_BASE, key_group_order, key_order};
use dkheader::KeyBindingItem;

/// Bytes of the version 1 entry on the ColdFire (`sizeof(dk_key_binding_def)`) and the offset of each field.
pub(super) const KEY_BINDING_ENTRY_BYTES: u32 = dkheader::KEY_BINDING_DEF_BYTES;
const ACTION: u32 = dkheader::KEY_BINDING_DEF_ACTION;
const HOLD: u32 = dkheader::KEY_BINDING_DEF_HOLD;
const PRESS: u32 = dkheader::KEY_BINDING_DEF_PRESS;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyBindingDecl {
    action: String,
    hold: u16,
    press: u16,
    at: u32,
}

impl KeyBindingDecl {
    pub(super) fn read(r: &ImageReader, at: u32) -> Result<KeyBindingDecl> {
        let action = r.string(at + ACTION, "a key binding's action")?;
        let who = format!("key binding of action {action:?}");
        let hold = r.half(at + HOLD, &who)?;
        let press = r.half(at + PRESS, &who)?;
        let keys = key_order().len() as u32;
        let groups = key_group_order().len() as u32;
        let is_key = |v: u16| (1..=keys).contains(&u32::from(v));
        let is_group =
            |v: u16| (KEY_GROUP_BASE + 1..=KEY_GROUP_BASE + groups).contains(&u32::from(v));
        if !is_key(hold) {
            return Err(err!(
                "{who}: hold {hold} is not a logical key (DK_KEY_*, 1 to {keys})"
            ));
        }
        if !is_key(press) && !is_group(press) {
            return Err(err!(
                "{who}: press {press} is neither a logical key nor a key group (DK_KEYGROUP_*)"
            ));
        }
        if hold == press {
            return Err(err!("{who}: the hold key is also the press key"));
        }
        Ok(KeyBindingDecl {
            action,
            hold,
            press,
            at,
        })
    }

    /// The id of the action the keys trigger.
    pub fn action(&self) -> &str {
        &self.action
    }
    pub fn hold(&self) -> u16 {
        self.hold
    }
    pub fn press(&self) -> u16 {
        self.press
    }
    pub fn at(&self) -> u32 {
        self.at
    }

    /// The header item of the binding.
    pub(super) fn item(&self) -> KeyBindingItem {
        KeyBindingItem::new(
            dkheader::name_hash(&self.action),
            self.at,
            self.hold,
            self.press,
        )
    }
}
