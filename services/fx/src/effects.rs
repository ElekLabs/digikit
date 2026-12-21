//! `Effects`: which module and which effect each effect row holds. The one answer to "who owns row k" and "which rows does module m have", and the route and the allowed routes of
//! a loaded effect. `DspRows`, `Knobs`, `Sends` and `Pages` ask it, or get the row as an argument; none of them keeps an owner of its own.
//!
//! A row is in one of three states: free; claimed by the DSP part (the loader reserved it for a module's effect record, nothing of the effect is loaded yet); loaded (the effect has its
//! page, and a send cell when it runs on a send bus). All-zero bytes are the free rows, so the owner `Fx` is made in place from zero bytes.
use crate::image::send_layout::KEY_MAX;
use crate::route::Route;
use core::num::NonZeroU8;
use dkrt_abi::dsp::MAX_FX;
#[cfg(test)]
pub(crate) mod fixture;
#[cfg(test)]
mod tests;

/// A module record + 1 (never 0): the module that holds a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModuleOwner(NonZeroU8);

impl ModuleOwner {
    /// The owner of module record `rec` (`None` past what a byte counts).
    pub fn of_record(rec: usize) -> Option<ModuleOwner> {
        u8::try_from(rec + 1).ok().and_then(ModuleOwner::of_byte)
    }

    /// The owner of the byte `module record + 1` (`None` for 0: nobody).
    pub fn of_byte(byte: u8) -> Option<ModuleOwner> {
        NonZeroU8::new(byte).map(ModuleOwner)
    }

    /// Module record + 1.
    pub fn byte(self) -> u8 {
        self.0.get()
    }

    /// The module record.
    pub fn record(self) -> usize {
        self.0.get() as usize - 1
    }
}

/// The module id of an effect's module: the name the settings keys carry (`fx/route/<id>`, `fx/send/<id>`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModuleId {
    bytes: [u8; 32],
    len: u8,
}

impl ModuleId {
    /// The id of the NUL terminated module name `name`: at most 31 characters are kept, the length is the name's up to 32.
    ///
    /// # Safety
    /// `name` is a NUL terminated string or has 32 readable bytes.
    pub unsafe fn of_name(name: *const u8) -> ModuleId {
        let mut bytes = [0u8; 32];
        let mut len = 0;
        while len < 32 && *name.add(len) != 0 {
            if len < 31 {
                bytes[len] = *name.add(len);
            }
            len += 1;
        }
        ModuleId {
            bytes,
            len: len as u8,
        }
    }

    /// The id from bytes (a host test builds one by hand).
    pub fn of_bytes(id: &[u8]) -> ModuleId {
        let mut bytes = [0u8; 32];
        let len = id.len().min(32);
        bytes[..len].copy_from_slice(&id[..len]);
        ModuleId {
            bytes,
            len: len as u8,
        }
    }

    /// The id's characters.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len as usize]
    }

    /// The 32 bytes, zero padded.
    pub(crate) fn padded(&self) -> &[u8; 32] {
        &self.bytes
    }

    /// The setting key `prefix` + the id into `buf` (`fx/route/<id>`, `fx/send/<id>`): the key's length.
    pub(crate) fn key(&self, prefix: &[u8], buf: &mut [u8; KEY_MAX]) -> usize {
        let id = self.as_bytes();
        buf[..prefix.len()].copy_from_slice(prefix);
        buf[prefix.len()..prefix.len() + id.len()].copy_from_slice(id);
        prefix.len() + id.len()
    }

    /// The name hash of the id; 0 for an empty id.
    pub fn hash(&self) -> u32 {
        if self.as_bytes().is_empty() {
            return 0;
        }
        // SAFETY: the bytes are 32 long and zero padded
        unsafe { name_hash(self.bytes.as_ptr()) }
    }
}

/// FNV-1a 32 of the NUL-terminated module name at `name` (at most 32 bytes): what tells the module of an effect row from another module with the same effect id.
///
/// # Safety
/// `name` is NUL terminated or has 32 readable bytes.
pub unsafe fn name_hash(name: *const u8) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    let mut i = 0;
    while i < 32 && *name.add(i) != 0 {
        h = (h ^ *name.add(i) as u32).wrapping_mul(0x0100_0193);
        i += 1;
    }
    h
}

/// The routes an effect's record allows (`ROUTE_*` bits) and its default route (`ROUTE_*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Routes {
    pub allow: u8,
    pub dflt: u8,
}

/// An effect that is loaded: its module, the module id, the routes its record allows and the route it runs on (a send bus when it holds a send cell).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effect {
    module: ModuleOwner,
    id: ModuleId,
    routes: Routes,
    route: Route,
}

impl Effect {
    /// An effect of `module` that runs on the master chain.
    pub fn new(module: ModuleOwner, id: ModuleId, routes: Routes) -> Effect {
        Effect {
            module,
            id,
            routes,
            route: Route::Master,
        }
    }

    pub fn module(&self) -> ModuleOwner {
        self.module
    }

    pub fn id(&self) -> &ModuleId {
        &self.id
    }

    pub fn routes(&self) -> Routes {
        self.routes
    }

    /// The route it runs on now.
    pub fn route(&self) -> Route {
        self.route
    }

    /// The effect holds a send cell: it runs on a send bus.
    pub fn on_send(&mut self) {
        self.route = Route::Send;
    }
}

/// One effect row. The first variant is the all-zero state.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Free = 0,
    Claimed { module: ModuleOwner },
    Loaded(Effect),
}

impl Row {
    /// The module that holds the row (`None`: free).
    pub fn module(&self) -> Option<ModuleOwner> {
        match self {
            Row::Free => None,
            Row::Claimed { module } => Some(*module),
            Row::Loaded(e) => Some(e.module),
        }
    }

    /// The loaded effect (`None`: free or only claimed).
    pub fn effect(&self) -> Option<&Effect> {
        match self {
            Row::Loaded(e) => Some(e),
            _ => None,
        }
    }
}

/// A set of effect rows, as a bit mask.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RowSet(u32);

impl RowSet {
    #[inline]
    pub fn contains(&self, row: usize) -> bool {
        row < MAX_FX && self.0 & (1 << row) != 0
    }

    pub fn len(&self) -> usize {
        let mut n = 0;
        for k in 0..MAX_FX {
            if self.contains(k) {
                n += 1;
            }
        }
        n
    }

    pub fn is_empty(&self) -> bool {
        self.0 == 0
    }

    /// The rows, lowest first.
    pub fn iter(&self) -> RowIter {
        RowIter {
            bits: self.0,
            at: 0,
        }
    }

    /// The `n`-th row, lowest first.
    pub fn nth(&self, n: usize) -> Option<usize> {
        let mut seen = 0;
        for k in 0..MAX_FX {
            if self.contains(k) {
                if seen == n {
                    return Some(k);
                }
                seen += 1;
            }
        }
        None
    }

    pub(crate) fn insert(&mut self, row: usize) {
        self.0 |= 1 << row;
    }
}

/// The rows of a `RowSet`, lowest first.
pub struct RowIter {
    bits: u32,
    at: usize,
}

impl Iterator for RowIter {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        while self.at < MAX_FX {
            let k = self.at;
            self.at += 1;
            if self.bits & (1 << k) != 0 {
                return Some(k);
            }
        }
        None
    }
}

/// The owner of the effect rows.
pub struct Effects {
    rows: [Row; MAX_FX],
}

impl Effects {
    /// The row `k`; a row past the table is free.
    pub fn row(&self, k: usize) -> &Row {
        const FREE: Row = Row::Free;
        self.rows.get(k).unwrap_or(&FREE)
    }

    /// All rows, in order.
    pub fn iter(&self) -> impl Iterator<Item = (usize, &Row)> {
        self.rows.iter().enumerate()
    }

    /// The rows module `module` holds (claimed or loaded), lowest first: its effect records are the rows in record order.
    pub fn of_module(&self, module: ModuleOwner) -> RowSet {
        let mut set = RowSet::default();
        for k in 0..self.rows.len() {
            if self.rows[k].module() == Some(module) {
                set.insert(k);
            }
        }
        set
    }

    /// Take the `n` lowest free rows below `limit` for `module` (the rows the image reserved): the rows taken. Fewer than `n` when the table has no more room; the loader's checks
    /// have counted the room before.
    pub fn claim(&mut self, module: ModuleOwner, n: usize, limit: usize) -> RowSet {
        let mut taken = RowSet::default();
        for k in 0..self.rows.len().min(limit) {
            if taken.len() == n {
                break;
            }
            if matches!(self.rows[k], Row::Free) {
                self.rows[k] = Row::Claimed { module };
                taken.insert(k);
            }
        }
        taken
    }

    /// The effect of a claimed row is loaded. False (nothing changes) unless the row is claimed by the effect's module.
    pub fn place(&mut self, k: usize, effect: Effect) -> bool {
        match self.rows.get_mut(k) {
            Some(row) if matches!(*row, Row::Claimed { module } if module == effect.module) => {
                *row = Row::Loaded(effect);
                true
            }
            _ => false,
        }
    }

    /// The effect of row `k` is unloaded: the row stays claimed by its module. False when no effect was loaded (safe to repeat).
    pub fn unload(&mut self, k: usize) -> bool {
        match self.rows.get_mut(k) {
            Some(row) => match row {
                Row::Loaded(effect) => {
                    *row = Row::Claimed {
                        module: effect.module,
                    };
                    true
                }
                _ => false,
            },
            None => false,
        }
    }

    /// Free every row `module` claimed (safe to repeat). A loaded row is not freed: its effect is unloaded first (`unload`), because the page, the knobs and the send cell
    /// of a loaded effect would otherwise outlive the row that names them.
    pub fn release(&mut self, module: ModuleOwner) {
        for row in self.rows.iter_mut() {
            debug_assert!(
                !matches!(*row, Row::Loaded(e) if e.module == module),
                "a loaded row is unloaded before it is released"
            );
            if matches!(*row, Row::Claimed { module: m } if m == module) {
                *row = Row::Free;
            }
        }
    }

    /// The loaded effect of row `k`.
    pub fn effect(&self, k: usize) -> Option<&Effect> {
        self.row(k).effect()
    }

    /// Row `k` holds a loaded effect (it has a page).
    pub fn is_loaded(&self, k: usize) -> bool {
        self.effect(k).is_some()
    }

    /// Row `k` holds a loaded effect that runs on a send bus (the FX view lists the send effects before the master effects).
    pub fn is_send(&self, k: usize) -> bool {
        matches!(self.effect(k), Some(e) if e.route() == Route::Send)
    }

    /// Rows held by a module, loaded or not (CAPACITY).
    pub fn held(&self) -> usize {
        self.rows.len() - self.free_below(MAX_FX)
    }

    /// Rows below `limit` that nobody holds.
    pub fn free_below(&self, limit: usize) -> usize {
        let mut n = 0;
        for k in 0..self.rows.len().min(limit) {
            if matches!(self.rows[k], Row::Free) {
                n += 1;
            }
        }
        n
    }
}
