//! The module list of the live image: what the project remembers of its modules. Only the user removes a module from it, by an unload or an untick (`forget_module`) or by
//! deleting its file: a module that could not be loaded stays.
use crate::current_project::*;
use crate::dkp::Room;
use crate::env::{Env, Event, ModuleId, ModuleWarning};
use dkrt_sdk::{logk, E_NOT_FOUND, E_SEL_COUNT};

/// Does an entry that is not loaded stay in the list? A reference to the closure, so that the list is built by one copy of the code.
pub type Keeps<'a, E> = dyn FnMut(&mut E, &ModuleId) -> bool + 'a;

impl CurrentProject {
    /// A stock save is about to write the image. The list becomes the loaded modules and the entries that are not loaded, whose file is still on the card. The store is not
    /// searched while a live job stages (the staging buffer is shared with the loader), and a search that fails keeps the entry.
    pub fn record_modules<E: Env + ?Sized>(&mut self, env: &mut E, room: Room) {
        self.update_modules(env, room, &mut |env, id| {
            env.live_op() != 0
                || !matches!(env.find_module_file(id.file().as_bytes()), Err(E_NOT_FOUND))
        });
    }

    /// The user removed the module of the file `path` (only its name counts): its entry goes, in RAM; a stock save writes the list. `left` is told the place of each entry
    /// that went, counted in the list without the ones that went before it.
    pub fn forget_module(&mut self, path: &[u8], left: &mut dyn FnMut(usize)) {
        if !self.is_bound() {
            return;
        }
        let name = path.rsplit(|&byte| byte == b'/').next().unwrap_or(path);
        let mut kept = ModuleSet::new();
        let mut gone = false;
        let mut at = 0;
        for (id, hash) in crate::dkp::modules(&self.live.0) {
            let Some(id) = ModuleId::new(id) else {
                continue;
            };
            if id.file().as_bytes() == name {
                gone = true;
                left(at);
            } else {
                kept.push(id, hash);
                at += 1;
            }
        }
        if gone {
            let mut list: [(&[u8], u32); MODULES_MAX] = [(&[], 0); MODULES_MAX];
            let count = kept.list(&mut list);
            // a shorter list needs no room
            if crate::dkp::set_modules(&mut self.live.0, Room::whole(), &list[..count]).is_ok() {
                self.note_change();
            }
        }
    }

    /// Is module `id` in the list?
    pub fn lists(&self, id: &ModuleId) -> bool {
        crate::dkp::modules(&self.live.0).any(|(listed, _)| listed == id.as_bytes())
    }

    /// Bring the list up to date: the loaded modules, and the entries that are not loaded and that `keeps` names. A list that differs counts as a change. When the entries do not
    /// all fit (`MODULES_MAX`, or `room` in the image) the loaded ones go first and each entry that is left out is told. An image too full for the loaded modules alone keeps the
    /// list it has. No current project: nothing.
    pub fn update_modules<E: Env + ?Sized>(
        &mut self,
        env: &mut E,
        room: Room,
        keeps: &mut Keeps<E>,
    ) {
        if !self.is_bound() {
            return;
        }
        let slot = self.slot().as_i32() as u32;
        let mut set = ModuleSet::of_project(env, &self.live.0, keeps, &mut |env, id| {
            not_kept(env, slot, id)
        });
        while !set.same_as_image(&self.live.0) {
            let mut list: [(&[u8], u32); MODULES_MAX] = [(&[], 0); MODULES_MAX];
            let count = set.list(&mut list);
            if crate::dkp::set_modules(&mut self.live.0, room, &list[..count]).is_ok() {
                self.note_change();
                for id in set.left_out() {
                    not_kept(env, slot, id);
                }
                return;
            }
            if !set.leave_out_last() {
                return;
            }
        }
    }
}

/// The project cannot hold the entry: one log line and the warning.
fn not_kept<E: Env + ?Sized>(env: &mut E, slot: u32, id: &ModuleId) {
    env.log(
        logk::PROJECT_MODULE,
        [slot, Event::NOT_KEPT, E_SEL_COUNT as u32, 0, id.hash()],
    );
    env.warn_module(ModuleWarning::NotKept, id);
}
