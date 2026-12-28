//! The module list of the live image: what the project remembers of its modules. Only the user removes a module from it, by an unload or an untick (`CurrentProject::removed`) or by
//! deleting its file: a module that could not be loaded stays.
use crate::current_project::*;
use crate::dkp::Room;
use crate::env::{Env, Event, ModuleId, ModuleWarning};
use dkrt_sdk::{logk, E_NOT_FOUND, E_SEL_COUNT};

/// Does an entry that is not loaded stay in the list? A reference to the closure, so that the list is built by one copy of the code.
pub type Keeps<'a, E> = dyn FnMut(&mut E, &ModuleId) -> bool + 'a;

impl CurrentProject {
    /// A stock save is about to write the image. The list becomes the loaded modules and the entries that are not loaded, whose file is still on the card and that the user did not remove. The store is not
    /// searched while a live job stages (the staging buffer is shared with the loader), and a search that fails keeps the entry.
    pub fn record_modules<E: Env + ?Sized>(&mut self, env: &mut E, room: Room) {
        let number = self.removal_number();
        self.update_modules(env, room, &mut |env, id| {
            !number.is_some_and(|number| env.module_removed(number, id.file().as_bytes()))
                && (env.live_op() != 0
                    || !matches!(env.find_module_file(id.file().as_bytes()), Err(E_NOT_FOUND)))
        });
    }

    /// Bring the list up to date: the loaded modules, and the entries that are not loaded and that `keeps` names. A list that differs counts as a change. The loaded modules go
    /// first when not all fit (`MODULES_MAX`, or `room` in the image), and each entry that is left out is told; an image with no room for them all holds the loaded ones alone,
    /// and one too full for those keeps the list it has. No current project: nothing.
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
        let set = ModuleSet::of_project(env, &self.live.0, keeps, &mut |env, id| {
            not_kept(env, slot, id)
        });
        if self.write_modules(room, &set) {
            return;
        }
        let loaded = ModuleSet::of_project(
            env,
            &self.live.0,
            &mut |env, id| {
                if keeps(env, id) {
                    not_kept(env, slot, id);
                }
                false
            },
            &mut |_, _| {},
        );
        self.write_modules(room, &loaded);
    }

    /// Put `set` into the image: false when the image has no room for it.
    fn write_modules(&mut self, room: Room, set: &ModuleSet) -> bool {
        if set.same_as_image(&self.live.0) {
            return true;
        }
        let mut list: [(&[u8], u32); MODULES_MAX] = [(&[], 0); MODULES_MAX];
        let count = set.list(&mut list);
        let written = crate::dkp::set_modules(&mut self.live.0, room, &list[..count]).is_ok();
        if written {
            self.note_change();
        }
        written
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
