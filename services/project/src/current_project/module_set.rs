//! The module list of a project, built from the list of its image and the content modules that are loaded now, with the store hash of each file. A project file's list is read in place,
//! never copied.
//!
//! The image's list is what the project remembers: an entry that is not loaded stays unless the caller says it goes. The order of the image's entries is kept and new modules follow
//! in the order of the runtime's module records, so an unchanged set gives the same bytes.
use crate::env::{Env, ModuleId};
use dkrt_sdk::REC_CEIL;

/// The most modules of a list: the runtime's module limit.
pub const MODULES_MAX: usize = REC_CEIL;
const _: () = assert!(
    MODULES_MAX <= 64,
    "the marks of a list are one bit per entry"
);

/// A list of modules with the store hash of each file, in order.
#[derive(Clone, Copy)]
pub struct ModuleSet {
    ids: [ModuleId; MODULES_MAX],
    hashes: [u32; MODULES_MAX],
    count: usize,
    /// The entries that are not loaded, and those of them that were left out for want of room.
    remembered: u64,
    left_out: u64,
}

impl ModuleSet {
    pub const fn new() -> ModuleSet {
        ModuleSet {
            ids: [ModuleId::EMPTY; MODULES_MAX],
            hashes: [0; MODULES_MAX],
            count: 0,
            remembered: 0,
            left_out: 0,
        }
    }

    /// The list of a project whose image is `image`: its entries that are loaded or that `keeps` names, then the loaded modules it does not have. The loaded modules all have a
    /// place; an entry that is not loaded and finds none goes to `over` (an id that is too long for a module is not one).
    pub fn of_project<E: Env + ?Sized>(
        env: &mut E,
        image: &[u8],
        keeps: &mut dyn FnMut(&mut E, &ModuleId) -> bool,
        over: &mut dyn FnMut(&mut E, &ModuleId),
    ) -> ModuleSet {
        let mut set = ModuleSet::new();
        let loaded = (0..MODULES_MAX)
            .filter(|&record| env.loaded_module(record).is_some())
            .count();
        let mut spare = MODULES_MAX - loaded;
        for (id, hash) in crate::dkp::modules(image) {
            let Some(id) = ModuleId::new(id) else {
                continue;
            };
            if set.contains(&id) {
                continue;
            }
            if let Some(module) = env.find_loaded(&id) {
                set.push(id, env.store_hash(module.path.as_bytes()));
            } else if keeps(env, &id) {
                if spare == 0 {
                    over(env, &id);
                } else {
                    spare -= 1;
                    set.remembered |= 1 << set.count;
                    set.push(id, hash);
                }
            }
        }
        for record in 0..MODULES_MAX {
            if let Some(module) = env.loaded_module(record) {
                if !set.contains(&module.id) {
                    set.push(module.id, env.store_hash(module.path.as_bytes()));
                }
            }
        }
        set
    }

    /// Leave out the last entry that is not loaded: `false` when every entry that is left is loaded.
    pub fn leave_out_last(&mut self) -> bool {
        let open = self.remembered & !self.left_out;
        if open == 0 {
            return false;
        }
        self.left_out |= 1 << (63 - open.leading_zeros());
        true
    }

    /// The entries that `leave_out_last` left out, in order.
    pub fn left_out(&self) -> impl Iterator<Item = &ModuleId> {
        (0..self.count)
            .filter(|&at| self.left_out & (1 << at) != 0)
            .map(|at| &self.ids[at])
    }

    /// The list holds the same ids with the same hashes, in the same order, as the module list of an image (an id that is too long for a module is not counted). The image's list
    /// is read in place, so it has no cap.
    pub fn same_as_image(&self, image: &[u8]) -> bool {
        let mut listed = self.entries();
        for (id, hash) in crate::dkp::modules(image) {
            let Some(id) = ModuleId::new(id) else {
                continue;
            };
            match listed.next() {
                Some((mine, mine_hash)) if *mine == id && mine_hash == hash => {}
                _ => return false,
            }
        }
        listed.next().is_none()
    }

    /// The entries that were not left out.
    fn entries(&self) -> impl Iterator<Item = (&ModuleId, u32)> {
        (0..self.count)
            .filter(|&at| self.left_out & (1 << at) == 0)
            .map(|at| (&self.ids[at], self.hashes[at]))
    }

    fn contains(&self, id: &ModuleId) -> bool {
        self.ids[..self.count].iter().any(|mine| mine == id)
    }

    pub(super) fn push(&mut self, id: ModuleId, hash: u32) {
        if self.count < MODULES_MAX {
            self.ids[self.count] = id;
            self.hashes[self.count] = hash;
            self.count += 1;
        }
    }

    /// The list as `dkp::set_modules` takes it: `out[..len]` is filled, the number is returned.
    pub fn list<'a>(&'a self, out: &mut [(&'a [u8], u32); MODULES_MAX]) -> usize {
        let mut at = 0;
        for (id, hash) in self.entries() {
            out[at] = (id.as_bytes(), hash);
            at += 1;
        }
        at
    }
}

impl Default for ModuleSet {
    fn default() -> Self {
        Self::new()
    }
}
