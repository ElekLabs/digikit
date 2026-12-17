//! The header table of a `.dkm` (docs/plans/runtime-and-services.md R7, docs/plans/sdk.md): the header pair `H_KEYS_OFF`/`H_KEYS_SIZE` locates it.
//! A versioned, tagged table that the packer writes and the runtime, the planner, the menu and the host tools read. Big-endian, 4-byte aligned:
//!
//! ```text
//! +0  u32 magic "DKTB"
//! +4  u16 version (4: the only one)
//! +6  u16 n_entries
//! +8  entries, in ascending tag order, each tag at most once:
//!       u16 tag, u16 count, u32 payload_bytes (a multiple of 4), the payload
//! ```
//!
//! There is one version. The writer always writes 4 and a reader refuses every other (`HeaderError::Format`: an older packer's file is
//! "built for an older runtime"); no tag is valid by version, each is valid by the role of the file (the loader checks that).
//! Version 4 is the table of docs/plans/extensibility.md section 3.1 and docs/plans/rc3-header-table-v4.md.
//!
//! Entries (the payload of each of `count` items):
//! - `NEEDS` (12 bytes): u32 name hash (`name_hash`), u32 minimum version (major << 16 | minor << 8 | patch), u32 flags (bit 0: hard, bit 1: the name is a platform
//!   capability, a platform module id of the image's `platform_set`, not a service; the other bits are 0).
//! - `USES` (12): u32 owner hash (a service, or `core`), u32 resource name hash, u32 count the module claims of that pool.
//! - `KEYS` (`count` groups of u32 service hash, u32 local kind, u32 n, then n u32 keys): the identities the module provides for a record kind of a service (machine keys
//!   for the machines service's machine kind, effect ids for fx, a shape id for lfo): one owner per (service, kind, key).
//! - `KINDS` (12): u32 local kind, u32 record length, u32 handler entry (image offset): the record kinds a service module owns; the owner is the file's own `PROVIDES` service.
//! - `SLOTS` (12): u32 slot id, u32 flags, u32 entry (image offset): the plug-in points the module takes (one owner each).
//! - `HOOKS` (8): u32 hook site, u32 entry (image offset): the hook sites the module takes (one owner each).
//! - `EXPORTS` (8): u32 name hash, u32 entry (image offset): the functions the module offers to other modules. Bit 31 of the entry makes the export
//!   visible only to a consumer that declares the service as its owner in `SERVICE_IMPORTS`. Bit 30 with bit 31 marks a resident-only query facet.
//! - `RESOURCES` (24): the pools a service module adds, owned by the file's `PROVIDES` service: u32 name hash, u32 limit value, u8 `limit_src` ([`limit_src`]: the value is
//!   a number, the hash of a `[limits]` profile key, unused for `init`, or the hash of a platform table name), u8 aggregate ([`aggregate`]), u8 `scale_src` ([`scale_src`]), u8 limit
//!   kind ([`limit_kind`]), u32 scale value, u32 owner hash and u32 name hash of the pool it draws from (0, 0: none).
//! - `PROVIDES` (8): u32 service name hash, u32 version: the services the module provides.
//! - `BIND` (`count` items of u32 site hash, u32 firmware address, u32 stock length, u32 trampoline offset (image offset), then the stock
//!   bytes padded to 4; at most 64 stock bytes): the firmware sites a service is bound to. The entry is used up exactly.
//! - `FW` (8): the first 8 bytes of the SHA-256 of the stock firmware image the file was bound to (the port file writes it when the file holds a
//!   firmware address; the port file, role 2, carries it). The loader compares it with the `fw_id` entry of the image's info table; a file has at most one.
//! - `FWNAMES` (12): u32 hash, u32 addr, u16 n, u8 kind, u8 flags: every firmware name (kind 0) and hook exit (kind 1) of one firmware, sorted by (kind,
//!   hash, n); flag bit 0 `absent` (a name that only another device has: it resolves to 0).
//! - `SITES` (20): u32 hook hash, u32 site address, u16 displaced length, u8 kind (0 raw, 1 tail, 2 stock, 3 patch: plain bytes, the length is 1, 2 or 4), u8 flags (bit 0 absent; bits 1 and 2 the context; bit 3 relay; bits 4 and 5 the
//!   relay policy: 0 single, 1 chain, 2 all; bits 6 and 7 reserved, 0), 8 bytes: the first 8 bytes of the SHA-256 of the displaced bytes. Sorted by hash.
//! - `TAILS` (40): u32 hook hash, then the [`TailRecipe`] of a relay site of `SITES` (flag bit 3): u16 resume offset, u8 step count, u8 0, 4 steps of u8 kind (0 copy, 1 `jsr abs.l`,
//!   2 `jmp abs.l`), u8 offset, u8 length, u8 0, u32 target (the unused ones 0). Sorted by hash, one item per relay site. Offsets and addresses only: the runtime builds the tail from the live site.
//! - `CALLBACK_ORDER` (8): the service name hash from `PROVIDES` and its unsigned callback order. A service file may have one item.
//! - `SERVICE_IMPORTS` (8): ColdFire import name hash and the service name hash that must own it.
//! - `PAYLOADS` (16): u32 service name hash (the owner, a hard need of the module), u16 local kind, u16 reserved (0), u32 offset in the file, u32 bytes. A
//!   body the file carries for a service to install (`Payloads` part): the core checks the bounds and the owner, never reads the body.
//! - `LABELS` (8): u32 pool name hash, 4 ASCII characters (space to tilde): the short text the menu shows for a pool of the file's service.
//! - `IDENTITY` (tag 21; 20 bytes, one item): what a content module is (type, category, author); see `identity.rs`. Only a module (role 0) carries it.
//! - `ACTIONS` (44) and `KEY_BINDINGS` (12): the actions of a content module and their default keys; see `shortcuts_table.rs`. Only a module (role 0) carries them.
//!
//! The packer always writes a table (a module that needs and keeps nothing has the 8-byte head). A file with no table or another magic is refused with `E_CONTRACT`.

use crate::{
    firmware::{bind_item_bytes, FW_BYTES, NAME_BYTES, SITE_BYTES},
    identity::IDENTITY_BYTES,
    keys::GROUP_HEAD,
    labels::LABEL_BYTES,
    records::PAYLOAD_BYTES,
    resources::RESOURCE_BYTES,
    shortcuts_table::{ACTION_BYTES, KEY_BINDING_BYTES},
    uses::USE_BYTES,
    ActionItem, Bind, Claim, Group, Identity, KeyBindingItem, KindDecl, Label, NameRec, Need, Pair,
    Payload, Resource, SiteRec, Slot, TailRec, TAIL_BYTES,
};

/// Header fields: offset of the table and its size in bytes.
pub const H_KEYS_OFF: u32 = 0x90;
pub const H_KEYS_SIZE: u32 = 0x94;

/// "DKTB" (`[limits.format] table_magic`).
pub const MAGIC: u32 = crate::TABLE_MAGIC;
/// The table version: the only one a writer writes and a reader accepts (`[limits.format] table_version`; a change of this table is a MINOR of the runtime).
pub const VERSION: u16 = crate::TABLE_VERSION as u16;
/// Bytes of the table head and of an entry head.
pub const HEAD: usize = 8;
pub const ENTRY_HEAD: usize = 8;
/// Most bytes of an ordinary header table the boot planner captures (`[limits.format] boot_table_max`, a budget value). The port file is trimmed before capture.
pub const BOOT_TABLE_MAX: usize = crate::BOOT_TABLE_MAX as usize;

/// The entry tags.
pub mod tag {
    pub const NEEDS: u16 = 1;
    pub const USES: u16 = 2;
    pub const KEYS: u16 = 3;
    pub const KINDS: u16 = 4;
    pub const SLOTS: u16 = 5;
    pub const HOOKS: u16 = 6;
    pub const EXPORTS: u16 = 7;
    pub const RESOURCES: u16 = 8;
    pub const PROVIDES: u16 = 9;
    pub const BIND: u16 = 10;
    pub const FW: u16 = 11;
    pub const FWNAMES: u16 = 12;
    pub const SITES: u16 = 13;
    pub const CALLBACK_ORDER: u16 = 14;
    pub const SERVICE_IMPORTS: u16 = 15;
    pub const PAYLOADS: u16 = 16;
    pub const LABELS: u16 = 17;
    pub const TAILS: u16 = 18;
    pub const ACTIONS: u16 = 19;
    pub const KEY_BINDINGS: u16 = 20;
    pub const IDENTITY: u16 = 21;
}

/// Bytes of one item of an entry with a fixed item size; `None` for `KEYS` and `BIND`, whose items vary.
pub fn item_bytes(t: u16) -> Option<usize> {
    if t == tag::NEEDS || t == tag::USES || t == tag::KINDS || t == tag::SLOTS {
        Some(12)
    } else if t == tag::RESOURCES {
        Some(RESOURCE_BYTES)
    } else if t == tag::FWNAMES {
        Some(NAME_BYTES)
    } else if t == tag::SITES {
        Some(SITE_BYTES)
    } else if t == tag::TAILS {
        Some(TAIL_BYTES)
    } else if t == tag::ACTIONS {
        Some(ACTION_BYTES)
    } else if t == tag::KEY_BINDINGS {
        Some(KEY_BINDING_BYTES)
    } else if t == tag::PAYLOADS {
        Some(PAYLOAD_BYTES)
    } else if t == tag::IDENTITY {
        Some(IDENTITY_BYTES)
    } else if t == tag::KEYS || t == tag::BIND {
        None
    } else {
        Some(8)
    }
}

/// Whether a tag and item count are valid. Every tag of the one version is; which tags a file may carry is the role rule of the loader.
pub(crate) fn valid_tag(tag: u16, count: usize) -> bool {
    (tag::NEEDS..=tag::IDENTITY).contains(&tag)
        && ((tag != tag::CALLBACK_ORDER && tag != tag::IDENTITY) || count == 1)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderError {
    /// The size does not match the entries, or the buffer is too small.
    Size,
    /// Not a table of this format (no table, another magic, or a version other than 4: the file is from an older or a newer packer).
    Format,
    /// An entry tag is unknown, out of order or twice.
    Tag,
    /// A count is above the limit.
    Count,
}

/// What the packer writes: every list may be empty.
#[derive(Clone, Copy, Debug, Default)]
pub struct Table<'a> {
    /// The service needs (flags: hard or not).
    pub needs: &'a [Need],
    /// The platform capability needs: written to `NEEDS` with [`NEED_PLATFORM`] set, after the service needs.
    pub platform_needs: &'a [Need],
    /// The claims of the module, by pool.
    pub claims: &'a [Claim],
    /// The key groups, by service and local kind.
    pub groups: &'a [Group<'a>],
    pub kinds: &'a [KindDecl],
    pub slots: &'a [Slot],
    pub hooks: &'a [Pair],
    pub exports: &'a [Pair],
    /// The pools the service adds (owner: the file's `PROVIDES` service).
    pub resources: &'a [Resource],
    /// (service name hash, version).
    pub provides: &'a [Pair],
    pub bind: &'a [Bind<'a>],
    /// The firmware identity items (a file has at most one; the loader refuses more).
    pub fw: &'a [[u8; FW_BYTES]],
    /// The firmware names of a port file.
    pub names: &'a [NameRec],
    /// The hook sites of a port file.
    pub sites: &'a [SiteRec],
    /// The tail recipes of the relay sites of a port file.
    pub tails: &'a [TailRec],
    /// The service identity and the order of its runtime callbacks.
    pub callback_order: Option<Pair>,
    pub service_imports: &'a [Pair],
    /// The bodies the file carries for services.
    pub payloads: &'a [Payload],
    /// The menu text of the service's pools.
    pub labels: &'a [Label],
    /// The actions a content module offers (docs/plans/shortcuts.md 8.8b).
    pub actions: &'a [ActionItem],
    /// The default key bindings of the module's actions.
    pub key_bindings: &'a [KeyBindingItem],
    /// What the module is (docs/plans/extensibility.md, the module menu); only a content module has one.
    pub identity: Option<Identity>,
}

impl Table<'_> {
    fn group_count(&self) -> usize {
        self.groups.len()
    }

    /// (tag, items, payload bytes) of each entry, in tag order.
    pub(crate) fn entries(&self) -> [(u16, usize, usize); 21] {
        let kb: usize = self
            .groups
            .iter()
            .map(|g| GROUP_HEAD + 4 * g.keys.len())
            .sum();
        let bb: usize = self
            .bind
            .iter()
            .map(|b| bind_item_bytes(b.stock.len()))
            .sum();
        let nn = self.needs.len() + self.platform_needs.len();
        let nu = self.claims.len();
        [
            (tag::NEEDS, nn, 12 * nn),
            (tag::USES, nu, USE_BYTES * nu),
            (tag::KEYS, self.group_count(), kb),
            (tag::KINDS, self.kinds.len(), 12 * self.kinds.len()),
            (tag::SLOTS, self.slots.len(), 12 * self.slots.len()),
            (tag::HOOKS, self.hooks.len(), 8 * self.hooks.len()),
            (tag::EXPORTS, self.exports.len(), 8 * self.exports.len()),
            (
                tag::RESOURCES,
                self.resources.len(),
                RESOURCE_BYTES * self.resources.len(),
            ),
            (tag::PROVIDES, self.provides.len(), 8 * self.provides.len()),
            (tag::BIND, self.bind.len(), bb),
            (tag::FW, self.fw.len(), FW_BYTES * self.fw.len()),
            (
                tag::FWNAMES,
                self.names.len(),
                NAME_BYTES * self.names.len(),
            ),
            (tag::SITES, self.sites.len(), SITE_BYTES * self.sites.len()),
            (
                tag::CALLBACK_ORDER,
                usize::from(self.callback_order.is_some()),
                8 * usize::from(self.callback_order.is_some()),
            ),
            (
                tag::SERVICE_IMPORTS,
                self.service_imports.len(),
                8 * self.service_imports.len(),
            ),
            (
                tag::PAYLOADS,
                self.payloads.len(),
                PAYLOAD_BYTES * self.payloads.len(),
            ),
            (
                tag::LABELS,
                self.labels.len(),
                LABEL_BYTES * self.labels.len(),
            ),
            (tag::TAILS, self.tails.len(), TAIL_BYTES * self.tails.len()),
            (
                tag::ACTIONS,
                self.actions.len(),
                ACTION_BYTES * self.actions.len(),
            ),
            (
                tag::KEY_BINDINGS,
                self.key_bindings.len(),
                KEY_BINDING_BYTES * self.key_bindings.len(),
            ),
            (
                tag::IDENTITY,
                usize::from(self.identity.is_some()),
                IDENTITY_BYTES * usize::from(self.identity.is_some()),
            ),
        ]
    }
}

/// Size of the table `t` writes: the head and one entry for each non-empty list.
pub fn table_size(t: &Table) -> usize {
    HEAD + t
        .entries()
        .iter()
        .filter(|e| e.1 != 0)
        .map(|e| ENTRY_HEAD + e.2)
        .sum::<usize>()
}

#[cfg(test)]
mod tests;
