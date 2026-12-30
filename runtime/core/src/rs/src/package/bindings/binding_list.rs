//! `BindingList`: which source controls which target, resolved for a reader. A pure resolver over what the loaded modules declare and the user's changes: it holds nothing.
//!
//! An action's bindings are this project's, else every project's, else the module's defaults (docs/plans/shortcuts.md 9.6). The user's bindings of all modules come first, then the
//! defaults, so a reader that lets the first of clashing keys win gives them to the user. Both halves are in load order.

use super::module_bindings::Action;
use super::saved_bindings::Unreadable;
use super::user_bindings::{ModuleChanges, Sources, UserBindings};
use crate::package::settings::{DeviceRecord, ProjectLayer};
use dkrt_abi::binding::{layer, BindingRow, SourceKind, TargetId};
use dkrt_abi::settings_scope::Scope;
use dkrt_sdk::module_owner::ModuleOwner;

pub(crate) struct BindingList<'a, P, D> {
    from: &'a Sources<'a, P, D>,
    user: &'a UserBindings,
}

/// A change that is not written yet: `target` would have `keys` keys of the user's (0: its module's).
#[derive(Clone, Copy)]
pub(crate) struct Pending {
    pub(crate) target: TargetId,
    pub(crate) keys: usize,
}

impl<'a, P: ProjectLayer, D: DeviceRecord> BindingList<'a, P, D> {
    pub(crate) fn over(
        from: &'a Sources<'a, P, D>,
        user: &'a UserBindings,
    ) -> BindingList<'a, P, D> {
        BindingList { from, user }
    }

    /// Copy the bindings whose source is of `kind` into `out`, starting at the `from`th of that kind: how many were copied (fewer than `out.len()` at the end). Each row says the module
    /// that owns it and the layer that decided it. Read from the start, every value of a loaded module that is not the form of any version (it reads as unchanged) is given to
    /// `damaged`, with its scope and version byte.
    pub(crate) unsafe fn rows(
        &self,
        kind: SourceKind,
        from: usize,
        out: &mut [BindingRow],
        damaged: &mut dyn FnMut(ModuleOwner, Scope, u8),
    ) -> usize {
        let (mut skip, mut copied) = (from, 0);
        self.each(
            kind,
            None,
            &mut |owner, changes| {
                for (scope, saved) in [
                    (Scope::Project, &changes.project),
                    (Scope::Device, &changes.device),
                ] {
                    if from == 0 && saved.unreadable() == Some(Unreadable::Damaged) {
                        damaged(owner, scope, saved.version());
                    }
                }
            },
            &mut |row| {
                if skip > 0 {
                    skip -= 1;
                } else if let Some(slot) = out.get_mut(copied) {
                    *slot = row;
                    copied += 1;
                }
            },
        );
        copied
    }

    /// Give `row` every binding of `kind`, in order, and `module` the changes of every module once. With `pending`, the list as it would be after that change (its new rows have no
    /// source yet).
    pub(crate) unsafe fn each(
        &self,
        kind: SourceKind,
        pending: Option<Pending>,
        module_changes: &mut dyn FnMut(ModuleOwner, &ModuleChanges),
        row: &mut dyn FnMut(BindingRow),
    ) {
        let pending_of = |target: TargetId| pending.filter(|p| p.target == target).map(|p| p.keys);
        let mut changes = ModuleChanges::new();
        let mut action = Action::EMPTY;
        // the user's bindings of all modules, then the defaults
        for defaults in [false, true] {
            for (owner, module) in self.from.directory.live() {
                self.user
                    .of_module(self.from.settings, (self.from.name)(owner), &mut changes);
                if !defaults {
                    module_changes(owner, &changes);
                }
                let id = module.module();
                let mut give = |item, source, layer| {
                    row(BindingRow {
                        source,
                        target: TargetId { module: id, item },
                        owner,
                        layer,
                    })
                };
                if defaults {
                    for i in 0..module.binding_count() {
                        let Some(entry) = module.binding(i) else {
                            continue;
                        };
                        let (item, source) = (entry.target(), entry.source());
                        let users = match pending_of(TargetId { module: id, item }) {
                            Some(keys) => keys != 0,
                            None => changes.own(module.declared(item), kind).is_some(),
                        };
                        if source.kind() == kind && !users {
                            give(item, source.code(), layer::MODULE_DEFAULT);
                        }
                    }
                    continue;
                }
                for i in 0..module.action_count() {
                    if module.action_at(i, &mut action).is_err() {
                        continue;
                    }
                    let item = action.item;
                    if let Some(keys) = pending_of(TargetId { module: id, item }) {
                        for _ in 0..keys {
                            give(item, [0; 4], layer::PROJECT);
                        }
                    } else {
                        let declared = module.declared(item);
                        let Some((decided, saved)) = changes.own(declared, kind) else {
                            continue;
                        };
                        let mut at = 1;
                        while let Some(source) = saved.next_source(&mut at, declared, kind) {
                            give(item, source.code(), decided);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
