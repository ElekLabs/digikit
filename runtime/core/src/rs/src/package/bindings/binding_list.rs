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
        self.each(kind, &mut |row| {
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

    /// Give `row` every binding of `kind`, in order, until it answers `false`.
    pub(crate) unsafe fn each(&self, kind: SourceKind, row: &mut dyn FnMut(BindingRow) -> bool) {
        for (owner, module) in self.from.directory.live() {
            let changes = self
                .user
                .of_module(self.from.settings, (self.from.name)(owner));
            let id = module.module();
            for action in module.actions() {
                let Some((decided, saved)) = changes.own(action.item, kind) else {
                    continue;
                };
                let target = TargetId {
                    module: id,
                    item: action.item,
                };
                for source in saved.sources(action.item, kind) {
                    if !row(BindingRow {
                        source: source.code(),
                        target,
                        owner,
                        layer: decided,
                    }) {
                        return;
                    }
                }
            }
        }
        for (owner, module) in self.from.directory.live() {
            let changes = self
                .user
                .of_module(self.from.settings, (self.from.name)(owner));
            for entry in module.defaults() {
                let source = entry.source();
                if source.kind() != kind || changes.own(entry.target(), kind).is_some() {
                    continue;
                }
                if !row(BindingRow {
                    source: source.code(),
                    target: TargetId {
                        module: module.module(),
                        item: entry.target(),
                    },
                    owner,
                    layer: layer::MODULE_DEFAULT,
                }) {
                    return;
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
