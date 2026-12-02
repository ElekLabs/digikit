//! The plug-in points of a module: `SLOTS`, `HOOKS`, `EXPORTS` and `PROVIDES`, and the words the loader reads from them (device masks, optional and patch hooks, bound exports).

use crate::{table::tag, PackageHeader};

/// The entry word of a `HOOKS` item of a service file: bits 0 to 22 are the image offset of the entry ([`HOOK_ENTRY_MASK`]), bit 23 is [`HOOK_OPTIONAL`], the top byte (bits 24 to
/// 31) is the device mask the packer wrote: bit `id - 1` is the device whose runtime id (`[digikit] id` of its device file) is `id`, no bit is every device. One hook name may
/// have an entry for each of disjoint devices (the port file of a device gives the site); the loader takes the items for its own device ([`hook_for_device`]) and drops the mask.
/// Runtime 0.14.0 changed this word (a 0.13 packer wrote bit 23 as part of the offset and [`HOOK_ENTRY_PATCH`] as 0xffffff), so every file of 0.14 carries a need of 0.14.0
/// and a 0.13 runtime refuses it by version (the loader takes one MINOR only).
pub const HOOK_ENTRY_MASK: u32 = 0x007f_ffff;
/// Bit 23 of the entry word of a `HOOKS` item: the hook is `optional` (`[[hook]] optional = true`): some firmware lacks its site. The loader drops such a hook where the port
/// lists the site as absent and refuses every other hook whose site is absent (the packer refuses it too, from the committed ports, so a file never reaches that).
pub const HOOK_OPTIONAL: u32 = 1 << 23;
pub const HOOK_DEVICES_SHIFT: u32 = 24;
/// The entry word of a `HOOKS` item that is a patch, not a hook: the offset bits are all set (no image has an entry there, `HOOK_ENTRY_MASK` is the largest offset a hook
/// entry can have and the packer refuses an image that large). The item names a `patch` site of the port file; the service gives the bytes in `init`
/// (`dk_service_declare_patch`). The device mask in the top byte works as for a hook.
pub const HOOK_ENTRY_PATCH: u32 = HOOK_ENTRY_MASK;

/// Whether the entry word of a `HOOKS` item (its device mask included) is that of a patch.
pub fn hook_is_patch(entry: u32) -> bool {
    entry & HOOK_ENTRY_MASK == HOOK_ENTRY_PATCH
}

/// Whether the entry word of a `HOOKS` item has the [`HOOK_OPTIONAL`] bit.
pub fn hook_is_optional(entry: u32) -> bool {
    entry & HOOK_OPTIONAL != 0
}

/// Whether a `HOOKS` item with entry word `entry` is for the device with runtime id `device_id` (1 to 8).
pub fn hook_for_device(entry: u32, device_id: u32) -> bool {
    let mask = entry >> HOOK_DEVICES_SHIFT;
    mask == 0 || (1..=8).contains(&device_id) && mask & (1 << (device_id - 1)) != 0
}
/// Bit 31 of an `EXPORTS` entry limits it to consumers that specify its provider.
pub const EXPORT_BOUND: u32 = 1 << 31;
/// Bit 30 explicitly identifies the resident query facet, never a card import.
pub const EXPORT_QUERY: u32 = 1 << 30;
pub const EXPORT_FLAGS: u32 = EXPORT_BOUND | EXPORT_QUERY;

/// One `HOOKS`, `EXPORTS`, `PROVIDES`, `CALLBACK_ORDER` or `SERVICE_IMPORTS` item: two words (the meaning is the entry's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair {
    pub a: u32,
    pub b: u32,
}

/// Flag of a `SLOTS` item: the slot is a DSP slot (a word of the slot block of core/dsp-link, `[[slot]] space = "dsp"` of an image adapter) and the entry is an offset in the
/// file's DSP section (the byte offset of a text symbol in the DSP image), not in the ColdFire image.
pub const SLOT_DSP: u32 = 0x100;
/// The device mask of a `SLOTS` item, in bits 16 to 23 of its flags: bit `id - 1` is the device whose runtime id (`[digikit] id` of its device file) is `id`. No bit is every
/// device. The loader skips an item whose mask lacks its own device: the slot belongs to the image of another device, and an unmasked slot that the image lacks is still refused.
pub const SLOT_DEVICES_SHIFT: u32 = 16;
pub const SLOT_DEVICES_MASK: u32 = 0xff << SLOT_DEVICES_SHIFT;

/// Whether a `SLOTS` item with `flags` is for the device with runtime id `device_id` (1 to 8).
pub fn slot_for_device(flags: u32, device_id: u32) -> bool {
    let mask = (flags & SLOT_DEVICES_MASK) >> SLOT_DEVICES_SHIFT;
    mask == 0 || (1..=8).contains(&device_id) && mask & (1 << (device_id - 1)) != 0
}

/// One `SLOTS` item: the slot id, its flags ([`SLOT_DSP`]) and the entry (image offset).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub id: u32,
    pub flags: u32,
    pub entry: u32,
}

impl<'a> PackageHeader<'a> {
    fn pairs(&self, t: u16) -> impl Iterator<Item = Pair> + 'a {
        let me = *self;
        (0..self.count(t)).filter_map(move |i| me.words(t, i).map(|w| Pair { a: w.0, b: w.1 }))
    }

    pub fn slots(&self) -> impl Iterator<Item = Slot> + 'a {
        let me = *self;
        (0..self.count(tag::SLOTS)).filter_map(move |i| {
            me.words(tag::SLOTS, i).map(|w| Slot {
                id: w.0,
                flags: w.1,
                entry: w.2,
            })
        })
    }

    pub fn hooks(&self) -> impl Iterator<Item = Pair> + 'a {
        self.pairs(tag::HOOKS)
    }

    pub fn exports(&self) -> impl Iterator<Item = Pair> + 'a {
        self.pairs(tag::EXPORTS)
    }

    /// The services the module provides: (name hash, version).
    pub fn provides(&self) -> impl Iterator<Item = (u32, u32)> + 'a {
        self.pairs(tag::PROVIDES).map(|p| (p.a, p.b))
    }
}

#[cfg(test)]
mod tests;
