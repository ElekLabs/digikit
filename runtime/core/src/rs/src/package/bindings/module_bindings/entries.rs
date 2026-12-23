//! The checked read of one entry of a module's tables: `parse` reads every entry with it, and the accessors of `ModuleBindings` read the same way again. An entry that does not pass is
//! a `Refusal` to the parse and no entry to an accessor.

use super::{Action, BindingEntry, ModuleBindings, TableAt};
use crate::package::bindings::reason::{Reason, Refusal, Table};
use crate::package::bindings::source::Source;
use dkheader::name_hash_bytes;
use dkrt_abi::binding::{ItemId, SourceKind};
use dkrt_sdk::shortcuts::{
    action_kind, binding_source, ACTION_DEF_ARG, ACTION_DEF_ID, ACTION_DEF_KIND, ACTION_DEF_LABEL,
    ACTION_DEF_OFF, ACTION_DEF_ON, ACTION_DEF_RESERVED_A, ACTION_DEF_RESERVED_B,
    ACTION_DEF_RESERVED_C, ACTION_DEF_SCOPE, ACTION_LABEL_BYTES, BINDING_DEF_KEY_HOLD,
    BINDING_DEF_KEY_PRESS, BINDING_DEF_NUMBER, BINDING_DEF_SOURCE, BINDING_DEF_TARGET,
};

/// The most characters of an action's id or of the action a binding names (patchkit refuses a longer one).
pub(super) const NAME_MAX: usize = 64;

impl TableAt {
    /// The address of entry `i` (under `count`: the parse checked that the entries lie inside the image).
    fn entry(&self, i: u32) -> u32 {
        self.first + i * self.stride
    }
}

impl ModuleBindings {
    /// The id of action `i`: the hash of its name.
    pub(super) fn action_id(&self, i: u32) -> Option<ItemId> {
        let bad = Refusal::of(Table::Actions, Some(i), Reason::OutsideImage);
        let t = self.actions;
        self.name(t.entry(i), t.stride, ACTION_DEF_ID, bad)
            .ok()
            .map(ItemId)
    }

    pub(super) fn action_at(&self, i: u32) -> Result<Action, Refusal> {
        let (at, size) = (self.actions.entry(i), self.actions.stride);
        let bad = |reason| Refusal::of(Table::Actions, Some(i), reason);
        let outside = bad(Reason::OutsideImage);
        let item = ItemId(self.name(at, size, ACTION_DEF_ID, outside)?);
        let mut label = [0u8; ACTION_LABEL_BYTES];
        let ptr = self.field(at, size, ACTION_DEF_LABEL, outside)?;
        self.memory
            .text(ptr, &mut label[..ACTION_LABEL_BYTES - 1])
            .ok_or(outside)?;
        if self.field(at, size, ACTION_DEF_KIND, outside)? != u32::from(action_kind::TRIGGER) {
            return Err(bad(Reason::NotTrigger));
        }
        for reserved in [
            ACTION_DEF_RESERVED_A,
            ACTION_DEF_RESERVED_B,
            ACTION_DEF_RESERVED_C,
        ] {
            if self.field(at, size, reserved, outside)? != 0 {
                return Err(bad(Reason::ReservedSet));
            }
        }
        let scope = match self.field(at, size, ACTION_DEF_SCOPE, outside)? {
            0 => 0,
            _ => self.name(at, size, ACTION_DEF_SCOPE, outside)?,
        };
        let on = self.callback(at, size, ACTION_DEF_ON, outside)?;
        let off = self.callback(at, size, ACTION_DEF_OFF, outside)?;
        // the argument is the module's own address: it is handed back to the module, never read here
        let arg = self.field(at, size, ACTION_DEF_ARG, outside)?;
        if on == 0 {
            return Err(bad(Reason::BadId));
        }
        Ok(Action {
            item,
            scope,
            label,
            on,
            off,
            arg,
        })
    }

    pub(super) fn binding_at(&self, i: u32) -> Result<BindingEntry, Refusal> {
        let (at, size) = (self.bindings.entry(i), self.bindings.stride);
        let bad = |reason| Refusal::of(Table::Bindings, Some(i), reason);
        let outside = bad(Reason::OutsideImage);
        let (name, len) = self.string(at, size, BINDING_DEF_TARGET, outside)?;
        // the kind is the first byte of its word, and the four bytes of the code follow it at the key's offsets
        let kind = (self.field(at, size, BINDING_DEF_SOURCE, outside)? >> 24) as u8;
        let half = |field: u32| self.memory.half(at + field).ok_or(outside);
        let code = match kind {
            binding_source::KEY => {
                let (hold, press) = (half(BINDING_DEF_KEY_HOLD)?, half(BINDING_DEF_KEY_PRESS)?);
                [
                    (hold >> 8) as u8,
                    hold as u8,
                    (press >> 8) as u8,
                    press as u8,
                ]
            }
            binding_source::CC | binding_source::NRPN | binding_source::NOTE => {
                let number = half(BINDING_DEF_NUMBER)?;
                [(number >> 8) as u8, number as u8, 0, 0]
            }
            _ => return Err(bad(Reason::UnknownSource)),
        };
        Ok(BindingEntry {
            name,
            len,
            source: Source::new(SourceKind(kind), code),
        })
    }

    /// The word at `field` of the entry at `at` whose `size` is `size`: a field appended after version 1 reads as 0 in an entry that does not have it.
    fn field(&self, at: u32, size: u32, field: u32, bad: Refusal) -> Result<u32, Refusal> {
        if size >= field + 4 {
            self.memory.word(at + field).ok_or(bad)
        } else {
            Ok(0)
        }
    }

    /// The NUL terminated name that the pointer at `field` points to, and its length; a null pointer, an unended or outside string are refused.
    fn string(
        &self,
        at: u32,
        size: u32,
        field: u32,
        bad: Refusal,
    ) -> Result<([u8; NAME_MAX], usize), Refusal> {
        let ptr = self.field(at, size, field, bad)?;
        let mut name = [0u8; NAME_MAX];
        let n = self.memory.text(ptr, &mut name).ok_or(bad)?;
        Ok((name, n))
    }

    /// The hash of that name.
    fn name(&self, at: u32, size: u32, field: u32, bad: Refusal) -> Result<u32, Refusal> {
        let (name, n) = self.string(at, size, field, bad)?;
        Ok(name_hash_bytes(&name[..n]))
    }

    /// A callback word of a trigger: 0, or an even address inside the module's image.
    fn callback(&self, at: u32, size: u32, field: u32, bad: Refusal) -> Result<u32, Refusal> {
        let f = self.field(at, size, field, bad)?;
        if f != 0 && (f & 1 != 0 || self.memory.inside(f, 1).is_none()) {
            return Err(bad);
        }
        Ok(f)
    }
}
