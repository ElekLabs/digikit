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
//! (`fail` and `release_record`), and the directory is the UI task's alone (`bindings`), so no read is under way when `withdraw` runs.
//! `fire` copies the callback out of the view, with the load generation of its module, lets the directory go and runs it.

use super::load_order::LoadOrder;
use super::module_bindings::{Action, ModuleBindings};
use super::reason::{Reason, Refusal, Table};
use super::totals::Totals;
use core::cell::RefCell;
use dkrt_abi::binding::{ActionInfo, ActionRow, TargetId};
use dkrt_abi::core_api::{CoreApi, ModuleFn};
use dkrt_abi::module_callback::ModuleCallback;
use dkrt_abi::PROVIDER_BASE;
use dkrt_sdk::module_owner::ModuleOwner;
use dkrt_sdk::{limits, E_FORMAT, E_NOT_FOUND, OK};

pub(crate) struct Directory {
    /// The view of the module in each record, from `hold` to `withdraw`. All zero is empty, so the static is `.bss`.
    held: [Option<ModuleBindings>; PROVIDER_BASE],
    /// The records that are live, in the order their modules were published.
    order: LoadOrder,
    revision: u32,
}

impl Directory {
    pub(crate) const fn new() -> Directory {
        Directory {
            held: [None; PROVIDER_BASE],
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
        self.held[rec] = Some(bindings);
        Ok(())
    }

    /// Would `hold` take `bindings` in record `rec`? Asked by `hold` and by a reload's check before anything is taken down. What `rec` holds now is not counted against
    /// them, as they replace it.
    pub(crate) fn admits(&self, rec: usize, bindings: &ModuleBindings) -> Result<(), Refusal> {
        let clash = self.held.iter().enumerate().any(|(other, held)| {
            other != rec && held.is_some_and(|h| h.module() == bindings.module())
        });
        if clash {
            return Err(Refusal::of(Table::Module, None, Reason::IdClash));
        }
        self.fits(rec, bindings.totals())
    }

    /// Room for a module with the totals `new` in record `rec`, beside what the other records hold.
    fn fits(&self, rec: usize, new: Totals) -> Result<(), Refusal> {
        let others = || {
            let held = self.held.iter().enumerate();
            held.filter_map(move |(other, h)| h.as_ref().filter(|_| other != rec))
        };
        let actions: usize = others().map(|h| h.totals().actions).sum();
        if actions + new.actions > limits::SHORTCUT_ACTIONS {
            return Err(Refusal::of(Table::Actions, None, Reason::Full));
        }
        let keys: usize = others().map(|h| h.totals().keys).sum();
        if !self.keys_fit(keys + new.keys) {
            return Err(Refusal::of(Table::Bindings, None, Reason::Full));
        }
        Ok(())
    }

    /// The module in record `rec` is live: what it holds is read from now on. Nothing is done for a record that holds nothing or is live already.
    pub(crate) fn publish(&mut self, rec: usize) {
        if let Some(held) = self.held[rec] {
            if self.order.append(rec) {
                self.moved_by(&held);
            }
        }
    }

    /// The module in record `rec` is gone, or its load failed: what it held is dropped. The revision moves when it was live.
    pub(crate) fn withdraw(&mut self, rec: usize) {
        let was_live = self.order.remove(rec);
        if let Some(held) = self.held[rec].take().filter(|_| was_live) {
            self.moved_by(&held);
        }
    }

    /// What readers see changed by `held` coming or going.
    fn moved_by(&mut self, held: &ModuleBindings) {
        if !held.is_empty() {
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// The live records with their views, in load order.
    pub(super) fn live(&self) -> impl Iterator<Item = (ModuleOwner, &ModuleBindings)> {
        self.order
            .records()
            .filter_map(|rec| Some((ModuleOwner::of_record(rec)?, self.held[rec].as_ref()?)))
    }

    /// Copy the actions of the live modules into `out`, starting at the `from`th, in load order and table order: how many were copied (fewer than `out.len()` at the end). The work:
    /// each action up to the last one copied is read, at most one per module record times `MODULE_ACTIONS`.
    pub(crate) fn actions(&self, from: usize, out: &mut [ActionRow]) -> usize {
        let all = self.live().flat_map(|(owner, held)| {
            let module = held.module();
            held.actions().map(move |a| ActionRow {
                target: TargetId {
                    module,
                    item: a.item,
                },
                owner,
                scope: a.scope,
                label: a.label,
            })
        });
        let mut copied = 0;
        for (slot, row) in out.iter_mut().zip(all.skip(from)) {
            *slot = row;
            copied += 1;
        }
        copied
    }

    /// Do the shortcuts hold `keys` key bindings? The rule of `fits`, for a change of the user's that adds one.
    pub(super) fn keys_fit(&self, keys: usize) -> bool {
        keys <= limits::SHORTCUT_BINDINGS
    }

    /// The live action `target` names, read from its module's image, with the record the module is loaded in.
    pub(super) fn find(&self, target: TargetId) -> Option<(ModuleOwner, Action)> {
        let (owner, held) = self.live().find(|(_, h)| h.module() == target.module)?;
        Some((owner, held.action(target.item)?))
    }

    /// Copy out what `CoreApi::action` tells of `target`. `E_NOT_FOUND` for a module that is not live or an action it does not declare.
    pub(crate) fn action(&self, target: TargetId, out: &mut ActionInfo) -> i32 {
        match self.find(target) {
            Some((_, a)) => {
                *out = ActionInfo {
                    scope: a.scope,
                    label: a.label,
                };
                OK
            }
            None => E_NOT_FOUND,
        }
    }

    /// The callback a press (`down`) or a release of `target` runs, holding the load generation its module has now, so that another file in the record never runs it.
    /// `Ok(None)` when the action has nothing for that edge, `E_NOT_FOUND` when the module is gone or does not declare it.
    pub(crate) fn resolve<C: CoreApi>(
        &self,
        core: &C,
        target: TargetId,
        down: bool,
    ) -> Result<Option<ModuleCallback>, i32> {
        let (owner, a) = self.find(target).ok_or(E_NOT_FOUND)?;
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
    /// action has nothing for this edge. `E_NOT_FOUND` runs nothing. The directory is let go before the module runs, so the module may ask it. UI task only.
    pub(crate) fn fire<C: CoreApi>(
        directory: &RefCell<Directory>,
        core: &C,
        target: TargetId,
        index: u32,
        down: bool,
    ) -> i32 {
        // its own statement: the borrow ends here
        let call = directory.borrow().resolve(core, target, down);
        match call {
            Ok(Some(callback)) => callback.call(core, index),
            Ok(None) => OK,
            Err(status) => status,
        }
    }
}

#[cfg(test)]
mod tests;
