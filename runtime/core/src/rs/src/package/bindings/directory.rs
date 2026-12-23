//! `Directory`: the published views of the loaded modules' tables (docs/plans/extensible-architecture.md 4.4) and the one place that runs a module's action. It holds one view
//! (`ModuleBindings`) for each module record, so every module that can load fits, and it keeps no rows: a service asks, copies out what it needs and keeps its own table under the
//! revision.
//!
//! The lifecycle has three verbs, all run by the loader's task: `hold` (after the module is placed and before its `init`, so a damaged table refuses the load and a module id that another
//! loaded module has is refused), `publish` (when the module goes live: readers see it and the revision moves) and `withdraw` (when the load fails or the module goes: the view goes and,
//! if it was live, the revision moves). Each is safe to repeat. A module with no table is held too, for its module id; publishing or withdrawing it moves no revision, as nothing a
//! reader sees changes.
//!
//! A view reads the module's image, so nothing may read it after `withdraw`. Two owners keep that: the loader withdraws a module's record before it frees the record's block
//! (`fail` and `release_record`), and the directory is reached only in the masked section of `bindings::with`, so a read that started ends before `withdraw` runs.
//! `fire` copies the callback out of the view in that section and runs it after.

use super::module_bindings::{Action, ModuleBindings};
use super::reason::{Reason, Refusal, Table};
use dkrt_abi::binding::{ActionInfo, TargetId};
use dkrt_abi::core_api::{CoreApi, ModuleFn};
use dkrt_abi::module_callback::ModuleCallback;
use dkrt_abi::PROVIDER_BASE;
use dkrt_sdk::module_owner::ModuleOwner;
use dkrt_sdk::{E_FORMAT, E_NOT_FOUND, OK};

pub(crate) struct Directory {
    /// The view of the module in each record, from `hold` to `withdraw`. All zero is empty, so the static is `.bss`.
    held: [Option<ModuleBindings>; PROVIDER_BASE],
    live: [bool; PROVIDER_BASE],
    revision: u32,
}

/// What `fire` runs: the callback of an action, copied out so that nothing of the directory is borrowed while module code runs.
#[derive(Clone, Copy)]
pub(crate) struct Call {
    owner: ModuleOwner,
    function: u32,
    arg: u32,
}

impl Call {
    /// Run the callback as its module, with `index`. Task context only: the core enters module code.
    pub(crate) fn run<C: CoreApi>(&self, core: &C, index: u32) -> i32 {
        // SAFETY: `function` is an even address inside the image of the module `owner`, which `parse` checked and which the directory published while the module is loaded: `resolve` found it live.
        let f: ModuleFn = unsafe { dkrt_abi::dev_fn!(self.function) };
        // SAFETY: `f` is code of the module `owner`, loaded when `resolve` copied it, and `arg` is what the module gave.
        match unsafe { ModuleCallback::of(core, self.owner.id(), f, self.arg as usize as *mut u8) }
        {
            Some(callback) => callback.call(core, index),
            None => E_FORMAT,
        }
    }
}

impl Directory {
    pub(crate) const fn new() -> Directory {
        Directory {
            held: [None; PROVIDER_BASE],
            live: [false; PROVIDER_BASE],
            revision: 0,
        }
    }

    /// A number that moves whenever what the directory answers may have changed: a module with a table published or withdrawn. A counter read, no work.
    pub(crate) fn revision(&self) -> u32 {
        self.revision
    }

    /// Keep the view of the module in record `rec` until it goes live. Refused: the module of another record has the same module id (a name hash is 32 bits, and the stable id
    /// of a target is made from it). Holding the same record again replaces what it held, which is live no longer.
    pub(crate) fn hold(&mut self, rec: usize, bindings: ModuleBindings) -> Result<(), Refusal> {
        let clash = self.held.iter().enumerate().any(|(other, held)| {
            other != rec && held.is_some_and(|h| h.module() == bindings.module())
        });
        if clash {
            return Err(Refusal::of(Table::Module, None, Reason::IdClash));
        }
        self.withdraw(rec);
        self.held[rec] = Some(bindings);
        Ok(())
    }

    /// The module in record `rec` is live: what it holds is read from now on. Nothing is done for a record that holds nothing or is live already.
    pub(crate) fn publish(&mut self, rec: usize) {
        if let Some(held) = self.held[rec].filter(|_| !self.live[rec]) {
            self.live[rec] = true;
            self.moved_by(&held);
        }
    }

    /// The module in record `rec` is gone, or its load failed: what it held is dropped. The revision moves when it was live.
    pub(crate) fn withdraw(&mut self, rec: usize) {
        let was_live = core::mem::replace(&mut self.live[rec], false);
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

    /// The live records with their views, in load order (the order of the records).
    fn live(&self) -> impl Iterator<Item = (ModuleOwner, &ModuleBindings)> {
        self.held
            .iter()
            .enumerate()
            .filter(|(rec, _)| self.live[*rec])
            .filter_map(|(rec, held)| Some((ModuleOwner::of_record(rec)?, held.as_ref()?)))
    }

    /// Each live module's view, in load order.
    pub(crate) fn each(&self, mut f: impl FnMut(ModuleOwner, &ModuleBindings)) {
        for (owner, held) in self.live() {
            f(owner, held);
        }
    }

    /// The live action `target` names, read from its module's image, with the record the module is loaded in.
    fn find(&self, target: TargetId) -> Option<(ModuleOwner, Action)> {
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

    /// The callback a press (`down`) or a release of `target` runs: `Ok(None)` when the action has nothing for that edge, `E_NOT_FOUND` when the module is gone or does not declare it.
    pub(crate) fn resolve(&self, target: TargetId, down: bool) -> Result<Option<Call>, i32> {
        let (owner, a) = self.find(target).ok_or(E_NOT_FOUND)?;
        let function = if down { a.on } else { a.off };
        Ok((function != 0).then_some(Call {
            owner,
            function,
            arg: a.arg,
        }))
    }

    /// Run the action `target` names as its module: a press (`down`) runs its `on`, a release its `off`, each with `index` (for a key group, the place of the key). `OK` also when the
    /// action has nothing for this edge. `E_NOT_FOUND` runs nothing. The directory is released before the module runs. Task context only.
    pub(crate) fn fire<C: CoreApi>(
        &self,
        core: &C,
        target: TargetId,
        index: u32,
        down: bool,
    ) -> i32 {
        match self.resolve(target, down) {
            Ok(Some(call)) => call.run(core, index),
            Ok(None) => OK,
            Err(status) => status,
        }
    }
}

#[cfg(test)]
mod tests;
