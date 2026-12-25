//! `UserBindings`: the user's changes to the bindings (docs/plans/shortcuts.md 9.6). The changes themselves are settings, one value per module and scope (`saved_bindings`); the only
//! state here is a counter that moves when a reader has something new to read.
//!
//! A change is all or nothing: a refusal (`SaveRefusal`) leaves every value as it was. "Every project" writes the device value first and then drops the project's entry of that
//! action; when the drop fails the device value is put back.

use super::binding_list::{BindingList, Pending};
use super::directory::Directory;
use super::saved_bindings::{Choice, SavedBindings, Unreadable};
use super::source::Source;
use crate::package::settings::{DeviceRecord, ProjectLayer, Settings};
use core::cell::Cell;
use dkrt_abi::binding::{layer, ItemId, SourceKind, TargetId};
use dkrt_abi::save_refusal::SaveRefusal;
use dkrt_abi::settings_owner::Owner;
use dkrt_abi::settings_refusal::Refusal;
use dkrt_abi::settings_scope::Scope;
use dkrt_sdk::limits;
use dkrt_sdk::module_owner::ModuleOwner;
use dkrt_sdk::proto::{E_SET_FULL, E_SET_NOKEY, E_SET_VALUE};

/// The module id of the module an owner names, without its NUL.
pub(crate) type ModuleName = fn(ModuleOwner) -> &'static [u8];

/// What a change or a resolution reads: what the loaded modules declare, the settings and the modules' ids.
pub(crate) struct Sources<'a, P, D> {
    pub(crate) directory: &'a Directory,
    pub(crate) settings: &'a Settings<P, D>,
    pub(crate) name: ModuleName,
}

/// The user's changes to one module, in both scopes.
pub(crate) struct ModuleChanges {
    pub(crate) project: SavedBindings,
    pub(crate) device: SavedBindings,
}

impl ModuleChanges {
    /// The value that decides `action` for sources of `kind`, with its layer: this project's entry, else every project's. `None`: the module's defaults.
    pub(crate) fn deciding(
        &self,
        action: ItemId,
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
    pub(crate) fn own(&self, action: ItemId, kind: SourceKind) -> Option<(u8, &SavedBindings)> {
        self.deciding(action, kind)
            .filter(|(_, saved)| saved.sources(action, kind).next().is_some())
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

    /// The changes to the module `name`. A value that cannot be read holds none.
    #[inline(never)]
    pub(crate) unsafe fn of_module<P: ProjectLayer, D: DeviceRecord>(
        &self,
        settings: &Settings<P, D>,
        name: &[u8],
    ) -> ModuleChanges {
        ModuleChanges {
            project: read(settings, Scope::Project, name).unwrap_or(SavedBindings::new()),
            device: read(settings, Scope::Device, name).unwrap_or(SavedBindings::new()),
        }
    }

    /// Give `target` the keys `keys`, in this project or in every project.
    pub(crate) unsafe fn rebind<P: ProjectLayer, D: DeviceRecord>(
        &self,
        from: &Sources<'_, P, D>,
        target: TargetId,
        scope: Scope,
        keys: [u8; 4],
    ) -> Result<(), SaveRefusal> {
        let name = from.name_of(target).ok_or(SaveRefusal::ModuleGone)?;
        self.fits(from, target, 1)?;
        let choice = Choice::Keys(Source::new(SourceKind::KEY, keys));
        self.change(from.settings, name, target.item, scope, choice)
    }

    /// Give `target` its module's keys again, in the scope that decides them now. Nothing is done when they are the module's already.
    pub(crate) unsafe fn reset<P: ProjectLayer, D: DeviceRecord>(
        &self,
        from: &Sources<'_, P, D>,
        target: TargetId,
    ) -> Result<(), SaveRefusal> {
        let name = from.name_of(target).ok_or(SaveRefusal::ModuleGone)?;
        let project = read(from.settings, Scope::Project, name)?;
        let device = read(from.settings, Scope::Device, name)?;
        let kind = SourceKind::KEY;
        let scope = if project.decides(target.item, kind) {
            Scope::Project
        } else if newer(&project) || newer(&device) {
            return Err(SaveRefusal::Newer);
        } else if device.decides(target.item, kind) {
            Scope::Device
        } else {
            return Ok(());
        };
        self.fits(from, target, 0)?;
        self.change(
            from.settings,
            name,
            target.item,
            scope,
            Choice::Default(kind),
        )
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
        BindingList::over(from, self).each(SourceKind::KEY, pending, &mut |row| {
            let held = at < limits::SHORTCUT_BINDINGS;
            at += 1;
            others += usize::from(held && row.target != target);
            past += usize::from(!held && row.target == target);
            true
        });
        (others, past)
    }

    unsafe fn change<P: ProjectLayer, D: DeviceRecord>(
        &self,
        settings: &Settings<P, D>,
        name: &[u8],
        action: ItemId,
        scope: Scope,
        choice: Choice,
    ) -> Result<(), SaveRefusal> {
        let project = read(settings, Scope::Project, name)?;
        if newer(&project) {
            return Err(SaveRefusal::Newer);
        }
        if scope == Scope::Project {
            let next = project.with(action, choice).ok_or(SaveRefusal::NoRoom)?;
            if !same(&next, &project) {
                put(settings, Scope::Project, name, &next)?;
                self.project_changed();
            }
            return Ok(());
        }
        let device = read(settings, Scope::Device, name)?;
        if newer(&device) {
            return Err(SaveRefusal::Newer);
        }
        let next = device.with(action, choice).ok_or(SaveRefusal::NoRoom)?;
        let write_device = !same(&next, &device);
        if write_device {
            put(settings, Scope::Device, name, &next)?;
        }
        let kind = SourceKind::KEY;
        let drop_entry = project.decides(action, kind);
        if drop_entry {
            let rest = project.without(action, kind);
            let dropped = if rest.is_empty() {
                settings
                    .remove(Scope::Project, Owner::BINDINGS, name)
                    .map_err(refusal)
            } else {
                put(settings, Scope::Project, name, &rest)
            };
            if let Err(why) = dropped {
                // it fitted before, so it fits again
                if write_device && put(settings, Scope::Device, name, &device).is_err() {
                    self.project_changed();
                }
                return Err(why);
            }
        }
        if write_device || drop_entry {
            self.project_changed();
        }
        Ok(())
    }
}

impl<P: ProjectLayer, D: DeviceRecord> Sources<'_, P, D> {
    /// The module id of the module that declares `target`; `None` when it is gone.
    fn name_of(&self, target: TargetId) -> Option<&'static [u8]> {
        let (owner, _) = self.directory.find(target)?;
        Some((self.name)(owner))
    }
}

/// The value of `name` in one scope; an empty one when there is none.
#[inline(never)]
unsafe fn read<P: ProjectLayer, D: DeviceRecord>(
    settings: &Settings<P, D>,
    scope: Scope,
    name: &[u8],
) -> Result<SavedBindings, SaveRefusal> {
    let read = SavedBindings::read(|buf| {
        settings
            .get_from(scope, Owner::BINDINGS, name, buf)
            .map(|n| n as usize)
    });
    match read {
        Ok(saved) => Ok(saved),
        Err(Refusal::Store(E_SET_NOKEY)) => Ok(SavedBindings::new()),
        Err(Refusal::Store(E_SET_VALUE)) => Ok(SavedBindings::too_long()),
        Err(other) => Err(refusal(other)),
    }
}

unsafe fn put<P: ProjectLayer, D: DeviceRecord>(
    settings: &Settings<P, D>,
    scope: Scope,
    name: &[u8],
    value: &SavedBindings,
) -> Result<(), SaveRefusal> {
    settings
        .put(scope, Owner::BINDINGS, name, value.bytes())
        .map_err(refusal)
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

/// Byte by byte: a slice comparison compiles to a call of `memcmp`, which the runtime does not link.
fn same(a: &SavedBindings, b: &SavedBindings) -> bool {
    a.bytes().len() == b.bytes().len() && a.bytes().iter().zip(b.bytes()).all(|(x, y)| x == y)
}

#[cfg(test)]
mod tests;
