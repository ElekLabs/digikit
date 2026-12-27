//! The checked read of one entry of a module's tables: `parse` reads every entry with it, and the accessors of `ModuleBindings` read the same way again. An entry that does not pass is
//! a `Refusal` to the parse and no entry to an accessor.

use super::{Action, BindingEntry, ModuleBindings};
use crate::package::bindings::module_tables::TableEntry;
use crate::package::bindings::reason::Reason;
use crate::package::bindings::source::Source;
use dkheader::name_hash_bytes;
use dkrt_abi::binding::{ItemId, SourceKind};
use dkrt_sdk::binding_keys;
use dkrt_sdk::shortcuts::{
    action_kind, binding_source, ACTION_DEF_ARG, ACTION_DEF_ID, ACTION_DEF_KIND, ACTION_DEF_LABEL,
    ACTION_DEF_OFF, ACTION_DEF_ON, ACTION_DEF_RESERVED_A, ACTION_DEF_RESERVED_B,
    ACTION_DEF_RESERVED_C, ACTION_DEF_SCOPE, ACTION_LABEL_BYTES, BINDING_DEF_KEY_HOLD,
    BINDING_DEF_KEY_PRESS, BINDING_DEF_NUMBER, BINDING_DEF_SOURCE, BINDING_DEF_TARGET,
};

/// The most characters of an action's id or of the action a binding names (patchkit refuses a longer one).
const NAME_MAX: usize = 64;

// a key's two halves, and the number of the other sources, are one word of the entry
const _: () = assert!(
    BINDING_DEF_KEY_PRESS == BINDING_DEF_KEY_HOLD + 2 && BINDING_DEF_NUMBER == BINDING_DEF_KEY_HOLD
);

impl ModuleBindings {
    /// The id of action `i`: the hash of its name.
    pub(super) fn action_id(&self, i: u32) -> Option<ItemId> {
        let name = self.string(&self.actions.entry(i), ACTION_DEF_ID)?;
        Some(ItemId(name_hash_bytes(name)))
    }

    /// Read action `i` into `out`: why that entry is refused, if it is. What `out` holds then is not an action.
    pub(in crate::package::bindings) fn action_at(
        &self,
        i: u32,
        out: &mut Action,
    ) -> Result<(), Reason> {
        let entry = self.actions.entry(i);
        let outside = Reason::OutsideImage;
        let word = |field| entry.word(&self.memory, field).ok_or(outside);
        out.item = self.action_id(i).ok_or(outside)?;
        let label = self.string_of(&entry, ACTION_DEF_LABEL, ACTION_LABEL_BYTES - 1);
        let label = label.ok_or(outside)?;
        // NUL padded: the label is shorter than the buffer
        for (n, to) in out.label.iter_mut().enumerate() {
            *to = label.get(n).copied().unwrap_or(0);
        }
        if word(ACTION_DEF_KIND)? != u32::from(action_kind::TRIGGER) {
            return Err(Reason::NotTrigger);
        }
        for reserved in [
            ACTION_DEF_RESERVED_A,
            ACTION_DEF_RESERVED_B,
            ACTION_DEF_RESERVED_C,
        ] {
            if word(reserved)? != 0 {
                return Err(Reason::ReservedSet);
            }
        }
        out.scope = match entry
            .pointer(&self.memory, ACTION_DEF_SCOPE)
            .ok_or(outside)?
        {
            0 => 0,
            page => match self.memory.text(page, NAME_MAX).ok_or(outside)? {
                // an empty page id names nothing
                [] => return Err(Reason::EmptyPage),
                name => name_hash_bytes(name),
            },
        };
        out.on = self.callback(&entry, ACTION_DEF_ON).ok_or(outside)?;
        out.off = self.callback(&entry, ACTION_DEF_OFF).ok_or(outside)?;
        // the argument is the module's own address: it is handed back to the module, never read here
        out.arg = entry.pointer(&self.memory, ACTION_DEF_ARG).ok_or(outside)?;
        if out.on == 0 {
            return Err(Reason::BadId);
        }
        Ok(())
    }

    pub(super) fn binding_at(&self, i: u32) -> Result<BindingEntry<'_>, Reason> {
        let entry = self.bindings.entry(i);
        let outside = Reason::OutsideImage;
        let name = self.string(&entry, BINDING_DEF_TARGET).ok_or(outside)?;
        let word = |field| entry.word(&self.memory, field).ok_or(outside);
        // the kind is the first byte of its word
        let kind = (word(BINDING_DEF_SOURCE)? >> 24) as u8;
        let code = match kind {
            binding_source::KEY => {
                let keys = word(BINDING_DEF_KEY_HOLD)?;
                binding_keys::check((keys >> 16) as u16, keys as u16)
                    .map_err(|_| Reason::BadKeys)?;
                keys
            }
            binding_source::CC | binding_source::NRPN | binding_source::NOTE => {
                word(BINDING_DEF_NUMBER)? & 0xffff_0000
            }
            _ => return Err(Reason::UnknownSource),
        };
        Ok(BindingEntry {
            name,
            source: Source::new(SourceKind(kind), code.to_be_bytes()),
        })
    }

    /// The NUL terminated name that the pointer at `field` points to; a null pointer, an unended or outside string are `None`.
    fn string(&self, entry: &TableEntry, field: u32) -> Option<&[u8]> {
        self.string_of(entry, field, NAME_MAX)
    }

    /// `string` of at most `max` characters.
    fn string_of(&self, entry: &TableEntry, field: u32, max: usize) -> Option<&[u8]> {
        self.memory.text(entry.pointer(&self.memory, field)?, max)
    }

    /// A callback word of a trigger: 0, or an even address inside the module's image.
    fn callback(&self, entry: &TableEntry, field: u32) -> Option<u32> {
        let f = entry.pointer(&self.memory, field)?;
        if f != 0 && !self.memory.callable(f) {
            return None;
        }
        Some(f)
    }
}
