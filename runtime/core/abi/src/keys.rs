//! A copy of the header table of a `.dkm` that the loader keeps for the commit, and what a service may read of it (`ModuleCommitCtx::keys`): the `[uses]` row counts, the machine
//! keys and effect ids (the keys table), and the declarations of a service file.
use crate::core_api::{CoreApi, ItemsTooSmall};
use crate::service::Declare;
use dkrt_sdk::{limits, E_CONTRACT, E_FORMAT, E_PLAN_FIT};

/// The keys one group of the table can list: the larger of the device's machine rows (`[limits.max] machine_rows`) and its effect slots (`DK_FX_MAX`), the groups the services
/// of the runtime list. A group with more keys than any row set holds is a damaged table (`E_FORMAT`).
pub const GROUP_KEYS: usize = if limits::MACHINE_ROWS > dkheader::MAX_FX as usize {
    limits::MACHINE_ROWS
} else {
    dkheader::MAX_FX as usize
};

/// A copy of the keys table (the staged file is overwritten by anything `init` reads from the store).
#[derive(Clone, Copy)]
pub struct KeysCopy {
    pub machine_rows: u32,
    pub param_rows: u32,
    pub page_rows: u32,
    /// The key groups of the table, one list per (service, local kind): the core reads the table, whoever uses its keys (`KeysCopy::keys_of`).
    lists: [KeyList; KeysCopy::LISTS_MAX],
    nlists: usize,
    /// the KINDS, SLOTS, HOOKS and EXPORTS entries of the table, and the RESOURCES whose limit is `init`'s to give, as `init`'s declarations must repeat them (`decl_matches`)
    pub decl: Declare,
    /// The HOOKS and SLOTS items that are not this device's (set aside by `set_aside_foreign_hooks` and the loader's role check) and the optional hooks the port lacks: a service
    /// declares every hook and fill it has, plain, and the commit leaves out the declarations that the table lists for another device only.
    pub foreign: [Aside; KeysCopy::FOREIGN_MAX],
    pub nforeign: usize,
}

/// The keys of one group (service, local kind) of the table.
#[derive(Clone, Copy)]
struct KeyList {
    service: u32,
    kind: u32,
    n: usize,
    keys: [u32; GROUP_KEYS],
}

impl KeyList {
    const EMPTY: KeyList = KeyList {
        service: 0,
        kind: 0,
        n: 0,
        keys: [0; GROUP_KEYS],
    };
}

/// One item of the table that is left out of the comparison with `init`'s declarations, and why the commit may leave out the declaration of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Aside {
    /// No item in this place.
    Free,
    /// A hook (name hash, entry offset): the table lists it for another device only, or it is `optional` and the port of this device lacks its site.
    Hook { hash: u32, entry: u32 },
    /// A fill (slot id) that the table lists for another device only.
    Slot { hash: u32 },
}

impl KeysCopy {
    /// Most items set aside for the comparison. A table with more is refused (`E_PLAN_FIT`), never compared with the part dropped.
    pub const FOREIGN_MAX: usize = 24;
    /// Most key groups (service, kind) of one table. A table with more is `E_FORMAT`.
    pub const LISTS_MAX: usize = 4;

    /// The keys of the group (`service`, local `kind`): none when the table has no such group. A service asks for the group of its own kind.
    pub fn keys_of(&self, service: u32, kind: u32) -> &[u32] {
        let mut i = 0;
        while i < self.nlists {
            let l = &self.lists[i];
            if l.service == service && l.kind == kind {
                return &l.keys[..l.n];
            }
            i += 1;
        }
        &[]
    }

    /// The keys a DSP section binds to: (keys of the group its voice records name, ids of the group its effect records match). A group is the DSP group by what its service
    /// declares for the kind (`dsp = "voice"` or `"fx"` in its `[[service.record]]`, read through `services`); the core names no service. The first group of a role counts,
    /// none gives an empty list.
    pub fn dsp_role_keys(&self, services: &crate::service::ServiceTable) -> (&[u32], &[u32]) {
        let (mut voice, mut fx): (&[u32], &[u32]) = (&[], &[]);
        let (mut have_voice, mut have_fx) = (false, false);
        for (service, kind, keys) in self.groups() {
            let role = services.dsp_role(service, kind);
            if role & dkrt_sdk::records::KIND_DSP_VOICE != 0 && !have_voice {
                (voice, have_voice) = (keys, true);
            } else if role & dkrt_sdk::records::KIND_DSP_FX != 0 && !have_fx {
                (fx, have_fx) = (keys, true);
            }
        }
        (voice, fx)
    }

    /// Every key group of the table: (service, local kind, keys).
    pub fn groups(&self) -> impl Iterator<Item = (u32, u32, &[u32])> {
        self.lists[..self.nlists]
            .iter()
            .map(|l| (l.service, l.kind, &l.keys[..l.n]))
    }

    /// Add `key` to the group (`service`, `kind`), opening it when new. `E_FORMAT` when the table has too many groups or a group has too many keys.
    pub fn add_key(&mut self, service: u32, kind: u32, key: u32) -> Result<(), i32> {
        let mut i = 0;
        while i < self.nlists && !(self.lists[i].service == service && self.lists[i].kind == kind) {
            i += 1;
        }
        if i == self.nlists {
            if i == KeysCopy::LISTS_MAX {
                return Err(E_FORMAT);
            }
            self.lists[i] = KeyList::EMPTY;
            self.lists[i].service = service;
            self.lists[i].kind = kind;
            self.nlists += 1;
        }
        let l = &mut self.lists[i];
        if l.n >= GROUP_KEYS {
            return Err(E_FORMAT);
        }
        l.keys[l.n] = key;
        l.n += 1;
        Ok(())
    }

    pub const fn empty() -> KeysCopy {
        KeysCopy {
            machine_rows: 0,
            param_rows: 0,
            page_rows: 0,
            lists: [KeyList::EMPTY; KeysCopy::LISTS_MAX],
            nlists: 0,
            decl: Declare::new(),
            foreign: [Aside::Free; KeysCopy::FOREIGN_MAX],
            nforeign: 0,
        }
    }

    /// Take the HOOKS items that are not for the device with runtime id `device_id` out of `decl` and keep their (hash, entry offset) in `foreign`: the table of a service file lists
    /// the hooks of every device (one name may have an entry for each of disjoint devices), the loader works with the items of its own (the device mask dropped; the `optional`
    /// bit stays for `filter_hooks`). A table with more such items than `FOREIGN_MAX` is `E_PLAN_FIT`.
    pub fn set_aside_foreign_hooks(&mut self, device_id: u32) -> Result<(), i32> {
        let d = &mut self.decl;
        let (mut from, mut to) = (0, 0);
        while from < d.n {
            let it = d.items[from];
            from += 1;
            if it.tag == dkheader::tag::HOOKS && !dkheader::hook_for_device(it.b, device_id) {
                let entry = it.b & dkheader::HOOK_ENTRY_MASK;
                Self::push_aside(
                    &mut self.foreign,
                    &mut self.nforeign,
                    Aside::Hook { hash: it.a, entry },
                )?;
                continue;
            }
            d.items[to] = it;
            if it.tag == dkheader::tag::HOOKS {
                // the items of this device keep the entry and the optional bit
                d.items[to].b &= dkheader::HOOK_ENTRY_MASK | dkheader::HOOK_OPTIONAL;
            }
            to += 1;
        }
        d.n = to;
        Ok(())
    }

    fn push_aside(
        list: &mut [Aside; KeysCopy::FOREIGN_MAX],
        n: &mut usize,
        item: Aside,
    ) -> Result<(), i32> {
        if *n == KeysCopy::FOREIGN_MAX {
            return Err(E_PLAN_FIT);
        }
        list[*n] = item;
        *n += 1;
        Ok(())
    }

    /// Keep the hook (`hash`, `entry`) out of the comparison: the port of this device lacks the site of an `optional` hook. `E_PLAN_FIT` when the list is full.
    pub fn set_aside_hook(&mut self, hash: u32, entry: u32) -> Result<(), i32> {
        Self::push_aside(
            &mut self.foreign,
            &mut self.nforeign,
            Aside::Hook { hash, entry },
        )
    }

    /// Keep the fill `hash` out of the comparison: the table lists it for another device only. `E_PLAN_FIT` when the list is full.
    pub fn set_aside_slot(&mut self, hash: u32) -> Result<(), i32> {
        Self::push_aside(&mut self.foreign, &mut self.nforeign, Aside::Slot { hash })
    }

    /// Whether the table lists the hook (`hash`, `entry`: the image offset, or `HOOK_ENTRY_PATCH`) for another device only, or as an optional hook the port lacks.
    pub fn lists_for_other_device(&self, hash: u32, entry: u32) -> bool {
        self.foreign[..self.nforeign].contains(&Aside::Hook { hash, entry })
    }

    /// Whether the table lists the fill `hash` for another device only.
    pub fn lists_slot_for_other_device(&self, hash: u32) -> bool {
        self.foreign[..self.nforeign].contains(&Aside::Slot { hash })
    }

    /// Parse the header table bytes. A file with no table, or another magic or version, is the format of runtime 0.7: `E_CONTRACT`; a damaged
    /// table is `E_FORMAT`. `role` is the role word of the file: only a service (1) declares its exports in `init`, so `decl` has the `EXPORTS` items of a service only; a
    /// module's exports are data for a service to look up by name, never published or linked.
    pub fn from_bytes(b: &[u8], role: u32) -> Result<KeysCopy, i32> {
        let mut k = KeysCopy::empty();
        let keys = dkheader::PackageHeader::parse(b).map_err(|e| {
            if e == dkheader::HeaderError::Format {
                E_CONTRACT
            } else {
                E_FORMAT
            }
        })?;
        k.machine_rows = keys.machine_rows();
        k.param_rows = keys.param_rows();
        k.page_rows = keys.page_rows();
        let mut g = 0;
        while let Some(group) = keys.group_ref(g) {
            g += 1;
            let (kind, list) = (group.kind, group.keys);
            let mut j = 0;
            while j < list.len() {
                k.add_key(group.service, kind, list.get(j))?;
                j += 1;
            }
        }
        for tg in [
            dkheader::tag::KINDS,
            dkheader::tag::SLOTS,
            dkheader::tag::HOOKS,
            dkheader::tag::EXPORTS,
        ] {
            if tg == dkheader::tag::EXPORTS && role == 0 {
                continue;
            }
            let mut i = 0;
            while let Some(w) = keys.words(tg, i) {
                // a DSP slot fill is dispatch code of the file's DSP section, not a function `init` declares: the packer wrote it from `[[fill]] space = "dsp"`
                // nor is the menu row one: it is data that the runtime reads from the file
                let row = tg == dkheader::tag::EXPORTS && w.0 == dkheader::MENU_ROW_EXPORT;
                if !(row || tg == dkheader::tag::SLOTS && w.1 & dkheader::SLOT_DSP != 0) {
                    k.decl.add(tg, w.0, w.1, w.2);
                }
                i += 1;
            }
        }
        // a pool is declared by `init` only when its limit is the service's to give (`limit_src` init); every other pool's limit, scale and parent are in the table, so there is
        // nothing for `init` to repeat. The limit of an init pool is a run-time fact, so only its name is compared (`Declare::resource`).
        let mut r = 0;
        while let Some(pool) = keys.resource(r) {
            r += 1;
            if pool.limit_src == dkheader::limit_src::INIT {
                k.decl.resource(pool.name, 0);
            }
        }
        if k.decl.full {
            return Err(E_FORMAT);
        }
        Ok(k)
    }
}

/// The keys of the group (`service`, local `kind`) among the `count` `KEYS` groups of `payload` (the items the table holds under `tag::KEYS`), at most 8, into `out`; their
/// count. The groups of one (service, kind) are joined in file order.
pub fn keys_in(payload: &[u8], count: usize, service: u32, kind: u32, out: &mut [u32; 8]) -> usize {
    let mut n = 0;
    let mut g = 0;
    while let Some(group) = dkheader::group_in(payload, count, g) {
        g += 1;
        let list = group.keys;
        if group.kind != kind || group.service != service {
            continue;
        }
        let mut j = 0;
        while j < list.len() && n < out.len() {
            out[n] = list.get(j);
            n += 1;
            j += 1;
        }
    }
    n
}

/// The keys of the group (`service`, local `kind`) among the `KEYS` items that `items` copies (`CoreApi::header_items` of one module; `out` takes at most 8): the keys a service numbers
/// or checks a record against. `Ok(0)` for a module without a table, an index the plan refused, and a (service, kind) the table does not list. The copy has the room of the largest
/// header table (`dkheader::table::BOOT_TABLE_MAX`), so a loader that keeps a table never overruns it; `Err` is the core's answer for a copy that would.
pub fn keys_from(
    items: impl FnOnce(&mut [u8]) -> Result<usize, ItemsTooSmall>,
    service: u32,
    kind: u32,
    out: &mut [u32; 8],
) -> Result<usize, ItemsTooSmall> {
    let mut bytes = [0u8; dkheader::table::BOOT_TABLE_MAX];
    let count = items(&mut bytes)?;
    Ok(keys_in(&bytes, count, service, kind, out))
}

/// The keys of the group (`service`, local `kind`) in the header table of the module at selection index `at` of `core`: `keys_from` over `CoreApi::header_items`. The core copies the
/// table's `KEYS` items and names no kind.
pub fn keys_of<C: CoreApi + ?Sized>(
    core: &C,
    at: u32,
    service: u32,
    kind: u32,
    out: &mut [u32; 8],
) -> Result<usize, ItemsTooSmall> {
    keys_from(
        |bytes| core.header_items(at, dkheader::tag::KEYS, bytes),
        service,
        kind,
        out,
    )
}

#[cfg(test)]
mod tests;
