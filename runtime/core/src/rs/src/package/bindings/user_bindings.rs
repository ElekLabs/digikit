//! `UserBindings`: the user's changes to the bindings (docs/plans/shortcuts.md 9.6). The changes themselves are settings, one value per module and scope (`saved_bindings`); the only
//! state here is a counter that moves when a reader has something new to read.
//!
//! A refusal (`SaveRefusal`) leaves every value as it was, but for `NotHere`. "Every project" writes the device value first, the write that can fail for room or on the card, and
//! then drops the project's entry of that action: a remove or a shorter value in the loaded project's memory, which needs no room. Nothing is written back. Should the drop fail
//! all the same, the device has the new value and this project keeps its own, and the refusal says so (`NotHere`).

use super::binding_list::{BindingList, Pending};
use super::declared_action::DeclaredAction;
use super::directory::Directory;
use super::module_bindings::Action;
use super::saved_bindings::{Choice, SavedBindings, Unreadable};
use super::source::Source;
use crate::package::settings::{DeviceRecord, ProjectLayer, Settings};
use core::cell::Cell;
use dkrt_abi::binding::{layer, ItemId, SourceKind, TargetId};
use dkrt_abi::save_refusal::SaveRefusal;
use dkrt_abi::settings_owner::Owner;
use dkrt_abi::settings_refusal::Refusal;
use dkrt_abi::settings_scope::Scope;
use dkrt_abi::written_stores::WrittenStores;
use dkrt_sdk::binding_keys;
use dkrt_sdk::limits;
use dkrt_sdk::module_owner::ModuleOwner;
use dkrt_sdk::proto::{E_SET_FULL, E_SET_NOKEY, E_SET_VALUE};

/// The module id of the module an owner names, without its NUL.
pub(crate) type ModuleName = fn(ModuleOwner) -> &'static [u8];

/// Told of a saved entry that gave way: of an action its module no longer has (`SavedBindings::set`).
pub(crate) type Forgot = fn(ModuleOwner, ItemId);

/// What a change or a resolution reads: what the loaded modules declare, the settings and the modules' ids.
pub(crate) struct Sources<'a, P, D> {
    pub(crate) directory: &'a Directory,
    pub(crate) settings: &'a Settings<P, D>,
    pub(crate) name: ModuleName,
    pub(crate) forgot: Forgot,
}

/// The user's changes to one module, in both scopes.
pub(crate) struct ModuleChanges {
    pub(crate) project: SavedBindings,
    pub(crate) device: SavedBindings,
}

impl ModuleChanges {
    pub(crate) const fn new() -> ModuleChanges {
        ModuleChanges {
            project: SavedBindings::new(),
            device: SavedBindings::new(),
        }
    }

    /// The value that decides `action` for sources of `kind`, with its layer: this project's entry, else every project's. `None`: the module's defaults.
    pub(crate) fn deciding(
        &self,
        action: DeclaredAction,
        kind: SourceKind,
    ) -> Option<(u8, &SavedBindings)> {
        if self.project.decides(action, kind) {
            Some((layer::PROJECT, &self.project))
        } else if self.device.decides(action, kind) {
            Some((layer::ALL_PROJECTS, &self.device))
        } else {
            None
        }
    }

    /// As `deciding`, only when the deciding entry gives sources of the user's: one that says "default" leaves the module's.
    pub(crate) fn own(
        &self,
        action: DeclaredAction,
        kind: SourceKind,
    ) -> Option<(u8, &SavedBindings)> {
        self.deciding(action, kind)
            .filter(|(_, saved)| saved.next_source(&mut 1, action, kind).is_some())
    }
}

pub(crate) struct UserBindings {
    changes: Cell<u32>,
}

impl UserBindings {
    pub(crate) const fn new() -> UserBindings {
        UserBindings {
            changes: Cell::new(0),
        }
    }

    /// Moves when a change altered bytes and when the project's values may be others.
    pub(crate) fn revision(&self) -> u32 {
        self.changes.get()
    }

    /// The current project is another one, or the project layer came or went.
    pub(crate) fn project_changed(&self) {
        self.changes.set(self.changes.get().wrapping_add(1));
    }

    /// The changes to the module `name`, into `changes`: in place, as they are two whole values. A value that cannot be read holds none.
    #[inline(never)]
    pub(crate) unsafe fn of_module<P: ProjectLayer, D: DeviceRecord>(
        &self,
        settings: &Settings<P, D>,
        name: &[u8],
        changes: &mut ModuleChanges,
    ) {
        for (scope, saved) in [
            (Scope::Project, &mut changes.project),
            (Scope::Device, &mut changes.device),
        ] {
            if read(settings, scope, name, saved).is_err() {
                saved.clear();
            }
        }
    }

    /// Give `target` the keys `keys`, in this project or in every project. The answer says which stores were written.
    pub(crate) unsafe fn rebind<P: ProjectLayer, D: DeviceRecord>(
        &self,
        from: &Sources<'_, P, D>,
        target: TargetId,
        scope: Scope,
        keys: [u8; 4],
    ) -> Result<WrittenStores, SaveRefusal> {
        let (owner, name, action) = from.module_of(target)?;
        // the shape rule of the shortcuts service, here as the last guard
        let press = u16::from_be_bytes([keys[2], keys[3]]);
        if binding_keys::is_group(press) != action.group {
            return Err(SaveRefusal::Shape);
        }
        self.fits(from, target, 1)?;
        let choice = Choice::Keys(Source::new(SourceKind::KEY, keys));
        let mut saved = SavedBindings::new();
        writable(from.settings, Scope::Project, name, &mut saved)?;
        let here = saved.decides(action, SourceKind::KEY);
        if scope == Scope::Device {
            writable(from.settings, scope, name, &mut saved)?;
        }
        let wrote = !saved.holds(action, choice);
        let mut written = WrittenStores::NONE;
        if wrote {
            written = self.give(from, (owner, name), scope, &mut saved, target, choice)?;
        }
        if scope == Scope::Device && here {
            let dropped = writable(from.settings, Scope::Project, name, &mut saved)
                .and_then(|()| self.take(from, name, Scope::Project, &mut saved, target.item));
            match dropped {
                Ok(project) => written = written.and(project),
                Err(why) => return Err(if wrote { SaveRefusal::NotHere } else { why }),
            }
        }
        Ok(written)
    }

    /// Give `target` its module's keys again, in the scope that decides them now: its entry there is dropped, except in a project over an entry of every project, which the
    /// project's "default" hides. Nothing is done when the keys are the module's already.
    pub(crate) unsafe fn reset<P: ProjectLayer, D: DeviceRecord>(
        &self,
        from: &Sources<'_, P, D>,
        target: TargetId,
    ) -> Result<WrittenStores, SaveRefusal> {
        let (owner, name, action) = from.module_of(target)?;
        let kind = SourceKind::KEY;
        let mut saved = SavedBindings::new();
        read(from.settings, Scope::Project, name, &mut saved)?;
        let here = saved.decides(action, kind);
        let newer_here = newer(&saved);
        read(from.settings, Scope::Device, name, &mut saved)?;
        let everywhere = saved.decides(action, kind);
        // an entry this runtime cannot read may be there
        let hidden = everywhere || newer(&saved);
        if !here {
            if newer_here || newer(&saved) {
                return Err(SaveRefusal::Newer);
            }
            if !everywhere {
                return Ok(WrittenStores::NONE);
            }
        }
        self.fits(from, target, 0)?;
        if !here {
            return self.take(from, name, Scope::Device, &mut saved, target.item);
        }
        read(from.settings, Scope::Project, name, &mut saved)?;
        let marker = Choice::Default(kind);
        if !hidden {
            self.take(from, name, Scope::Project, &mut saved, target.item)
        } else if saved.holds(action, marker) {
            Ok(WrittenStores::NONE)
        } else {
            self.give(
                from,
                (owner, name),
                Scope::Project,
                &mut saved,
                target,
                marker,
            )
        }
    }

    /// Write `saved`, the value of `scope`, with `choice` for `target`.
    unsafe fn give<P: ProjectLayer, D: DeviceRecord>(
        &self,
        from: &Sources<'_, P, D>,
        (owner, name): (ModuleOwner, &[u8]),
        scope: Scope,
        saved: &mut SavedBindings,
        target: TargetId,
        choice: Choice,
    ) -> Result<WrittenStores, SaveRefusal> {
        let live = |item| {
            let other = TargetId {
                module: target.module,
                item,
            };
            from.directory.find(other, &mut Action::EMPTY).is_some()
        };
        let forgot = saved
            .set(target.item, choice, live)
            .map_err(|_| SaveRefusal::NoRoom)?;
        let written = self.write(from.settings, scope, name, saved)?;
        if let Some(item) = forgot {
            (from.forgot)(owner, item);
        }
        Ok(written)
    }

    /// Write `saved`, the value of `scope`, without the entry of `item`.
    unsafe fn take<P: ProjectLayer, D: DeviceRecord>(
        &self,
        from: &Sources<'_, P, D>,
        name: &[u8],
        scope: Scope,
        saved: &mut SavedBindings,
        item: ItemId,
    ) -> Result<WrittenStores, SaveRefusal> {
        saved.take_out(item, SourceKind::KEY);
        self.write(from.settings, scope, name, saved)
    }

    /// Write `saved` as the value of `scope` and count the change. An empty value of a project goes with its key; the device record has no remove.
    #[inline(never)]
    unsafe fn write<P: ProjectLayer, D: DeviceRecord>(
        &self,
        settings: &Settings<P, D>,
        scope: Scope,
        name: &[u8],
        saved: &SavedBindings,
    ) -> Result<WrittenStores, SaveRefusal> {
        let written = if saved.is_empty() && scope == Scope::Project {
            settings.remove(scope, Owner::BINDINGS, name)
        } else {
            settings.put(scope, Owner::BINDINGS, name, saved.bytes())
        };
        written.map_err(refusal)?;
        self.project_changed();
        Ok(WrittenStores::of(scope))
    }

    /// Judge the table the shortcuts would hold after `target` got `keys` keys of the user's (0: its module's again): every other binding that has a place in it now keeps one, and
    /// new keys have a place too. Else nothing is saved.
    unsafe fn fits<P: ProjectLayer, D: DeviceRecord>(
        &self,
        from: &Sources<'_, P, D>,
        target: TargetId,
        keys: usize,
    ) -> Result<(), SaveRefusal> {
        let (others, _) = self.places(from, target, None);
        let (after, past) = self.places(from, target, Some(Pending { target, keys }));
        if after < others || (keys != 0 && past != 0) {
            return Err(SaveRefusal::ShortcutsFull);
        }
        Ok(())
    }

    /// How many bindings of other targets the table holds, and how many of `target` do not fit in it.
    unsafe fn places<P: ProjectLayer, D: DeviceRecord>(
        &self,
        from: &Sources<'_, P, D>,
        target: TargetId,
        pending: Option<Pending>,
    ) -> (usize, usize) {
        let (mut at, mut others, mut past) = (0, 0, 0);
        BindingList::over(from, self).each(SourceKind::KEY, pending, &mut |_, _| {}, &mut |row| {
            let held = at < limits::SHORTCUT_BINDINGS;
            at += 1;
            others += usize::from(held && row.target != target);
            past += usize::from(!held && row.target == target);
        });
        (others, past)
    }
}

impl<P: ProjectLayer, D: DeviceRecord> Sources<'_, P, D> {
    /// The module that declares `target`, its module id and what it declares of the action.
    fn module_of(
        &self,
        target: TargetId,
    ) -> Result<(ModuleOwner, &'static [u8], DeclaredAction), SaveRefusal> {
        let (owner, action) = self
            .directory
            .declared(target)
            .ok_or(SaveRefusal::ModuleGone)?;
        Ok((owner, (self.name)(owner), action))
    }
}

/// The value of `name` in one scope into `saved`; an empty one when there is none.
#[inline(never)]
unsafe fn read<P: ProjectLayer, D: DeviceRecord>(
    settings: &Settings<P, D>,
    scope: Scope,
    name: &[u8],
    saved: &mut SavedBindings,
) -> Result<(), SaveRefusal> {
    let read = saved.load(|buf| {
        settings
            .get_from(scope, Owner::BINDINGS, name, buf)
            .map(|n| n as usize)
    });
    match read {
        Ok(()) => {}
        Err(Refusal::Store(E_SET_NOKEY)) => saved.clear(),
        Err(Refusal::Store(E_SET_VALUE)) => saved.too_long(),
        Err(other) => return Err(refusal(other)),
    }
    Ok(())
}

/// `read` for a value that is about to be written: one of a newer runtime is refused.
unsafe fn writable<P: ProjectLayer, D: DeviceRecord>(
    settings: &Settings<P, D>,
    scope: Scope,
    name: &[u8],
    saved: &mut SavedBindings,
) -> Result<(), SaveRefusal> {
    read(settings, scope, name, saved)?;
    if newer(saved) {
        return Err(SaveRefusal::Newer);
    }
    Ok(())
}

fn refusal(why: Refusal) -> SaveRefusal {
    match why {
        Refusal::NoProject => SaveRefusal::NoProject,
        Refusal::Store(E_SET_FULL) => SaveRefusal::NoRoom,
        _ => SaveRefusal::Store,
    }
}

fn newer(saved: &SavedBindings) -> bool {
    saved.unreadable() == Some(Unreadable::Newer)
}

#[cfg(test)]
mod tests;
