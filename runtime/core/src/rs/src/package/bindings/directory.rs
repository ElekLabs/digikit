//! `Directory`: the published tables of the loaded modules (docs/plans/extensible-architecture.md 4.4) and the one place that runs a module's action. It holds what the loader parsed
//! (`ModuleBindings`), never reads a module's image and keeps no derived rows: a service asks, copies out what it needs and keeps its own table under the revision.
//!
//! The lifecycle has three verbs, all run by the loader's task: `hold` (after the module is placed and before its `init`, so a damaged table refuses the load and a module id that another
//! loaded module has is refused), `publish` (when the module goes live: readers see it and the revision moves) and `withdraw` (when the load fails or the module goes: the values go and,
//! if they were live, the revision moves). Each is safe to repeat. Only a module with a table takes a slot.

use super::module_bindings::{Action, ModuleBindings};
use super::reason::{Reason, Refusal, Table};
use dkrt_abi::binding::{ActionInfo, TargetId};
use dkrt_abi::core_api::{CoreApi, ModuleFn};
use dkrt_abi::module_callback::ModuleCallback;
use dkrt_sdk::module_owner::ModuleOwner;
use dkrt_sdk::{E_FORMAT, E_NOT_FOUND, OK};

/// Modules with a table that the directory holds at once (13 KiB: a module with all 16 actions and 8 bindings takes about 0.8 KiB). The shortcuts service has room for two such modules
/// of full tables, so this is not the tight limit; a module past it is refused at its load, with `Reason::NoRoom`.
pub(crate) const DIRECTORY_MODULES: usize = 16;

struct Slot {
    /// The record the module is loaded in.
    rec: u8,
    live: bool,
    bindings: ModuleBindings,
}

pub(crate) struct Directory {
    slots: [Option<Slot>; DIRECTORY_MODULES],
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
        const NONE: Option<Slot> = None;
        Directory {
            slots: [NONE; DIRECTORY_MODULES],
            revision: 0,
        }
    }

    /// A number that moves whenever what the directory answers may have changed: a module published or withdrawn. A counter read, no work.
    pub(crate) fn revision(&self) -> u32 {
        self.revision
    }

    fn slot_of(&self, rec: usize) -> Option<usize> {
        self.slots
            .iter()
            .position(|s| s.as_ref().is_some_and(|s| usize::from(s.rec) == rec))
    }

    /// Keep the tables of the module in record `rec` until it goes live. A module with no table keeps nothing. Refused: another module of a different record has the same module id (a
    /// name hash is 32 bits, and the stable id of a target is made from it), or no slot is free. Holding the same record again replaces what it held.
    pub(crate) fn hold(&mut self, rec: usize, bindings: ModuleBindings) -> Result<(), Refusal> {
        let own = self.slot_of(rec);
        if bindings.is_empty() {
            return Ok(());
        }
        let clash = self
            .slots
            .iter()
            .flatten()
            .any(|s| usize::from(s.rec) != rec && s.bindings.module() == bindings.module());
        if clash {
            return Err(Refusal::of(Table::Module, None, Reason::IdClash));
        }
        let at = own
            .or_else(|| self.slots.iter().position(Option::is_none))
            .ok_or(Refusal::of(Table::Module, None, Reason::NoRoom))?;
        // a record held again (a load that repeats) is live no longer: it goes live with `publish`
        self.slots[at] = Some(Slot {
            rec: rec as u8,
            live: false,
            bindings,
        });
        Ok(())
    }

    /// The module in record `rec` is live: what it holds is read from now on. Nothing is done for a record that holds nothing or is live already.
    pub(crate) fn publish(&mut self, rec: usize) {
        let Some(at) = self.slot_of(rec) else { return };
        if let Some(slot) = self.slots[at].as_mut().filter(|s| !s.live) {
            slot.live = true;
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// The module in record `rec` is gone, or its load failed: what it held is dropped. The revision moves when it was live.
    pub(crate) fn withdraw(&mut self, rec: usize) {
        if let Some(at) = self.slot_of(rec) {
            let live = self.slots[at].as_ref().is_some_and(|s| s.live);
            self.slots[at] = None;
            if live {
                self.revision = self.revision.wrapping_add(1);
            }
        }
    }

    /// Each live module's tables, in load order (the order of the records).
    pub(crate) fn each(&self, mut f: impl FnMut(ModuleOwner, &ModuleBindings)) {
        let mut order: [Option<&Slot>; DIRECTORY_MODULES] = [None; DIRECTORY_MODULES];
        let mut n = 0;
        for s in self.slots.iter().flatten().filter(|s| s.live) {
            order[n] = Some(s);
            n += 1;
        }
        order[..n].sort_unstable_by_key(|s| s.map(|s| s.rec));
        for s in order[..n].iter().flatten() {
            if let Some(owner) = ModuleOwner::of_record(usize::from(s.rec)) {
                f(owner, &s.bindings);
            }
        }
    }

    /// The live action `target` names, with the record its module is loaded in.
    fn find(&self, target: TargetId) -> Option<(ModuleOwner, Action)> {
        let slot = self
            .slots
            .iter()
            .flatten()
            .find(|s| s.live && s.bindings.module() == target.module)?;
        let action = *slot.bindings.action(target.item)?;
        Some((ModuleOwner::of_record(usize::from(slot.rec))?, action))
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
