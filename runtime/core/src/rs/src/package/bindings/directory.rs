//! `Directory`: the published views of the loaded modules' tables (docs/plans/extensible-architecture.md 4.4) and the one place that runs a module's action. It holds one view
//! (`ModuleBindings`) for each module record, and it keeps no rows: a service asks, copies out what it needs and keeps its own table under the
//! revision. It owns the load order (`LoadOrder`): a module takes the last place when it is published and gives it up when it is withdrawn, so a module loaded anew is the newest.
//!
//! The lifecycle has three verbs, all run by the loader's task: `hold` (after the module is placed and before its `init`, so a damaged table refuses the load and a module id that another
//! loaded module has is refused), `publish` (when the module goes live: readers see it and the revision moves) and `withdraw` (when the load fails or the module goes: the view goes and,
//! if it was live, the revision moves). Each is safe to repeat. A module with no table is held too, for its module id; publishing or withdrawing it moves no revision, as nothing a
//! reader sees changes.
//!
//! A view reads the module's image, so nothing may read it after `withdraw`. Two owners keep that: the loader withdraws a module's record before it frees the record's block
//! (`fail` and `stop_record`), and the directory is the UI task's alone (`bindings`), so no read is under way when `withdraw` runs.
//! `fire` copies the callback out of the view, with the load generation of its module, lets the directory go and runs it.

use super::declared_action::DeclaredAction;
use super::load_order::LoadOrder;
use super::module_bindings::{Action, ModuleBindings};
use super::reason::{Reason, Refusal, Table};
use core::cell::RefCell;
use dkrt_abi::binding::{ActionInfo, ActionRow, TargetId};
use dkrt_abi::core_api::{CoreApi, ModuleFn};
use dkrt_abi::module_callback::ModuleCallback;
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::PROVIDER_BASE;
use dkrt_sdk::module_owner::ModuleOwner;
use dkrt_sdk::{limits, E_FORMAT, E_NOT_FOUND, E_RANGE, OK};

pub(crate) struct Directory {
    /// The view of the module in each record, from `hold` to `withdraw`. An empty slot is all zero, so the static is `.bss`.
    held: [Option<ModuleBindings>; PROVIDER_BASE],
    /// The records that are live, in the order their modules were published.
    order: LoadOrder,
    revision: u32,
}

impl Directory {
    pub(crate) const fn new() -> Directory {
        Directory {
            held: [const { None }; PROVIDER_BASE],
            order: LoadOrder::new(),
            revision: 0,
        }
    }

    /// A number that moves whenever what the directory answers may have changed: a module with a table published or withdrawn. A counter read, no work.
    pub(crate) fn revision(&self) -> u32 {
        self.revision
    }

    /// Keep the view of the module in record `rec` until it goes live. Refused: the module of another record has the same module id (a name hash is 32 bits, and the stable id
    /// of a target is made from it), or the modules of the other records and this one declare more actions or key bindings than the shortcuts hold (`[limits.max]` of
    /// sdk/decl; a binding counts whether or not it will work). Holding the same record again replaces what it held, which is live no longer.
    pub(crate) fn hold(&mut self, rec: usize, bindings: ModuleBindings) -> Result<(), Refusal> {
        self.admits(rec, &bindings)?;
        self.withdraw(rec);
        if let Some(slot) = self.held.get_mut(rec) {
            *slot = Some(bindings);
        }
        Ok(())
    }

    /// Would `hold` take `bindings` in record `rec`? Asked by `hold` and by a reload's check before anything is taken down. What `rec` holds now is not counted against
    /// them, as they replace it.
    pub(crate) fn admits(&self, rec: usize, bindings: &ModuleBindings) -> Result<(), Refusal> {
        let mut totals = bindings.totals();
        for (other, slot) in self.held.iter().enumerate() {
            let Some(held) = slot.as_ref().filter(|_| other != rec) else {
                continue;
            };
            if held.module() == bindings.module() {
                return Err(Refusal::of(Table::Module, None, Reason::IdClash));
            }
            totals.actions += held.totals().actions;
            totals.keys += held.totals().keys;
        }
        if totals.actions > limits::SHORTCUT_ACTIONS {
            return Err(Refusal::of(Table::Actions, None, Reason::Full));
        }
        if totals.keys > limits::SHORTCUT_BINDINGS {
            return Err(Refusal::of(Table::Bindings, None, Reason::Full));
        }
        Ok(())
    }

    fn held(&self, rec: usize) -> Option<&ModuleBindings> {
        self.held.get(rec)?.as_ref()
    }

    /// The module in record `rec` is live: what it holds is read from now on. Nothing is done for a record that holds nothing or is live already.
    pub(crate) fn publish(&mut self, rec: usize) {
        let Some(empty) = self.held(rec).map(ModuleBindings::is_empty) else {
            return;
        };
        if self.order.append(rec) && !empty {
            self.moved();
        }
    }

    /// The module in record `rec` is gone, or its load failed: what it held is dropped. The revision moves when it was live.
    pub(crate) fn withdraw(&mut self, rec: usize) {
        let was_live = self.order.remove(rec);
        let shown = was_live && self.held(rec).is_some_and(|h| !h.is_empty());
        if let Some(slot) = self.held.get_mut(rec) {
            *slot = None;
        }
        if shown {
            self.moved();
        }
    }

    /// What readers see changed.
    fn moved(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    /// The live records with their views, in load order.
    pub(super) fn live(&self) -> impl Iterator<Item = (ModuleOwner, &ModuleBindings)> {
        self.order.records().iter().filter_map(|&rec| {
            let rec = usize::from(rec);
            Some((ModuleOwner::of_record(rec)?, self.held(rec)?))
        })
    }

    /// Copy the actions of the live modules into `out`, starting at the `from`th, in load order and table order, each with what the device `device` has of its key groups: how many were copied (fewer than `out.len()` at the end). The work:
    /// each action up to the last one copied is read, at most one per module record times `MODULE_ACTIONS`.
    pub(crate) fn actions(
        &self,
        device: Option<&DeviceProfile>,
        from: usize,
        out: &mut [ActionRow],
    ) -> usize {
        let (mut skip, mut copied) = (from, 0);
        let mut a = Action::EMPTY;
        for (owner, held) in self.live() {
            for i in 0..held.action_count() {
                let Some(row) = out.get_mut(copied) else {
                    return copied;
                };
                if held.action_at(i, &mut a).is_err() {
                    continue;
                }
                if skip > 0 {
                    skip -= 1;
                    continue;
                }
                let group = held.declared(a.item).group;
                let has = |code: u16| device.and_then(|d| d.key_group(u32::from(code))).is_some();
                *row = ActionRow {
                    target: TargetId {
                        module: held.module(),
                        item: a.item,
                    },
                    owner,
                    group,
                    no_group: group && !held.groups(a.item).any(has),
                    scope: a.scope,
                    label: a.label,
                };
                copied += 1;
            }
        }
        copied
    }

    /// Read the live action `target` names from its module's image into `out`: the record the module is loaded in.
    pub(super) fn find(&self, target: TargetId, out: &mut Action) -> Option<ModuleOwner> {
        let (owner, held) = self.live().find(|(_, h)| h.module() == target.module)?;
        held.action(target.item, out).then_some(owner)
    }

    /// The record of the live module that declares `target`, and what it declares of the action.
    pub(super) fn declared(&self, target: TargetId) -> Option<(ModuleOwner, DeclaredAction)> {
        let owner = self.find(target, &mut Action::EMPTY)?;
        let (_, held) = self.live().find(|(_, h)| h.module() == target.module)?;
        Some((owner, held.declared(target.item)))
    }

    /// Copy out what `CoreApi::action` tells of `target`. `E_NOT_FOUND` for a module that is not live or an action it does not declare.
    pub(crate) fn action(&self, target: TargetId, out: &mut ActionInfo) -> i32 {
        let mut a = Action::EMPTY;
        if self.find(target, &mut a).is_none() {
            return E_NOT_FOUND;
        }
        *out = ActionInfo {
            scope: a.scope,
            label: a.label,
        };
        OK
    }

    /// The callback a press (`down`) or a release of `target` runs, holding the load generation its module has now, so that another file in the record never runs it.
    /// `Ok(None)` when the action has nothing for that edge, `E_NOT_FOUND` when the module is gone or does not declare it,
    /// `E_RANGE` for a number that a numbered action does not have.
    pub(crate) fn resolve<C: CoreApi>(
        &self,
        core: &C,
        target: TargetId,
        index: u32,
        down: bool,
    ) -> Result<Option<ModuleCallback>, i32> {
        let mut a = Action::EMPTY;
        let owner = self.find(target, &mut a).ok_or(E_NOT_FOUND)?;
        if a.count > 1 && index >= a.count {
            return Err(E_RANGE);
        }
        let function = if down { a.on } else { a.off };
        if function == 0 {
            return Ok(None);
        }
        // SAFETY: `function` is an even address inside the image of the module `owner`, which `parse` checked and which the directory published while the module is loaded.
        let f: ModuleFn = unsafe { dkrt_abi::dev_fn!(function) };
        // SAFETY: `f` is code of the module `owner`, which is loaded, and `arg` is what the module gave.
        unsafe { ModuleCallback::of(core, owner.id(), f, a.arg as usize as *mut u8) }
            .map(Some)
            .ok_or(E_FORMAT)
    }

    /// Run the action `target` names as its module: a press (`down`) runs its `on`, a release its `off`, each with `index` (for a key group, the place of the key). `OK` also when the
    /// action has nothing for this edge. `E_NOT_FOUND` and `E_RANGE` run nothing. The directory is let go before the module runs, so the module may ask it. UI task only.
    pub(crate) fn fire<C: CoreApi>(
        directory: &RefCell<Directory>,
        core: &C,
        target: TargetId,
        index: u32,
        down: bool,
    ) -> i32 {
        // its own statement: the borrow ends here
        let call = directory.borrow().resolve(core, target, index, down);
        match call {
            Ok(Some(callback)) => callback.call(core, index),
            Ok(None) => OK,
            Err(status) => status,
        }
    }
}

#[cfg(test)]
mod tests;
