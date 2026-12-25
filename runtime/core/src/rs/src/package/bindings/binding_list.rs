//! `BindingList`: which source controls which target, resolved for a reader. A pure resolver over what the loaded modules declare and the user's changes: it holds nothing.
//!
//! An action's bindings are this project's, else every project's, else the module's defaults (docs/plans/shortcuts.md 9.6). The user's bindings of all modules come first, then the
//! defaults, so a reader that lets the first of clashing keys win gives them to the user. Both halves are in load order.

use super::saved_bindings::Unreadable;
use super::user_bindings::{Sources, UserBindings};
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
    /// that owns it and the layer that decided it.
    pub(crate) unsafe fn rows(
        &self,
        kind: SourceKind,
        from: usize,
        out: &mut [BindingRow],
    ) -> usize {
        let (mut skip, mut copied) = (from, 0);
        if out.is_empty() {
            return 0;
        }
        self.each(kind, None, &mut |row| {
            if skip > 0 {
                skip -= 1;
                return true;
            }
            out[copied] = row;
            copied += 1;
            copied < out.len()
        });
        copied
    }

    /// Give `row` every binding of `kind`, in order, until it answers `false`. With `pending`, the list as it would be after that change (its new rows have no source yet).
    pub(crate) unsafe fn each(
        &self,
        kind: SourceKind,
        pending: Option<Pending>,
        row: &mut dyn FnMut(BindingRow) -> bool,
    ) {
        let pending_of = |target: TargetId| pending.filter(|p| p.target == target).map(|p| p.keys);
        // the user's bindings of all modules, then the defaults
        for defaults in [false, true] {
            for (owner, module) in self.from.directory.live() {
                let changes = self
                    .user
                    .of_module(self.from.settings, (self.from.name)(owner));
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
                    for entry in module.defaults() {
                        let (item, source) = (entry.target(), entry.source());
                        let users = match pending_of(TargetId { module: id, item }) {
                            Some(keys) => keys != 0,
                            None => changes.own(item, kind).is_some(),
                        };
                        if source.kind() == kind
                            && !users
                            && !give(item, source.code(), layer::MODULE_DEFAULT)
                        {
                            return;
                        }
                    }
                    continue;
                }
                for action in module.actions() {
                    let item = action.item;
                    if let Some(keys) = pending_of(TargetId { module: id, item }) {
                        for _ in 0..keys {
                            if !give(item, [0; 4], layer::PROJECT) {
                                return;
                            }
                        }
                    } else if let Some((decided, saved)) = changes.own(item, kind) {
                        for source in saved.sources(item, kind) {
                            if !give(item, source.code(), decided) {
                                return;
                            }
                        }
                    }
                }
            }
        }
    }

    /// Give `damaged` every value of a loaded module that is not the form of any version: it reads as unchanged.
    pub(crate) unsafe fn damaged(&self, mut damaged: impl FnMut(ModuleOwner, Scope, u8)) {
        for (owner, _) in self.from.directory.live() {
            let changes = self
                .user
                .of_module(self.from.settings, (self.from.name)(owner));
            for (scope, saved) in [
                (Scope::Project, &changes.project),
                (Scope::Device, &changes.device),
            ] {
                if saved.unreadable() == Some(Unreadable::Damaged) {
                    damaged(owner, scope, saved.version());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
