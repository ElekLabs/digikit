//! Binding and unbinding: what a plan asks, the load of a file, an empty project, leaving and a failed load.
use crate::current_project::*;
use crate::dkp::{self, Ignore, Image, AREA};
use crate::env::{Env, SlotRecord};
use dkrt_sdk::logk;
use dkrt_sdk::E_NOT_FOUND;

impl CurrentProject {
    /// Do what a plan asks (`Applied`). `buffer` is scratch. (If-let chain, not a `match`: see `Task::prepare`.)
    pub fn apply<E: Env + ?Sized>(
        &mut self,
        env: &mut E,
        buffer: &mut Image,
        effect: Effect,
    ) -> Applied {
        if let Effect::BindFile { slot, record, file } = effect {
            let applied = self.load_file(env, buffer, slot, file);
            if applied == Applied::Vanished {
                // it vanished or changed between the two reads: no data this time
                self.bind_empty(env, buffer, slot, &record, None);
            }
            return applied;
        }
        if let Effect::BindEmpty {
            slot,
            record,
            ignored,
        } = effect
        {
            self.bind_empty(env, buffer, slot, &record, ignored);
        } else if let Effect::EmptyCurrent { slot, record } = effect {
            dkp::reset(
                &mut buffer.0,
                env.device(),
                slot as u8,
                &record.name,
                record.stamp,
            );
            self.install(env, buffer);
            self.file = None;
            self.dirty = false;
        } else if let Effect::AdoptForSave { slot } = effect {
            self.adopt(slot, None);
        }
        Applied::Done
    }

    /// A save of a project that is in no slot is about to start: the live image, with what the parts and modules hold of it, is the project of the save's slot from now on. Nothing
    /// for a bound project (a save into another slot takes the image when its files are planned) and for a save that writes nothing (no record). A start installs no image, so
    /// one is made here: the empty project of the save's slot.
    pub fn adopt_unbound<E: Env + ?Sized>(
        &mut self,
        env: &E,
        slot: u32,
        record: Option<SlotRecord>,
        stamp: u32,
    ) {
        let (false, Some(record)) = (self.is_bound(), record) else {
            return;
        };
        if !dkp::image_ok(&self.live.0) {
            let at = slot as u8;
            dkp::reset(
                &mut self.live.0,
                env.device(),
                at,
                &record.name,
                record.stamp,
            );
        }
        self.adopt(slot, Some(stamp));
    }

    /// The image goes with a save into `slot` (`BoundView::adopted_for_save`).
    fn adopt(&mut self, slot: u32, stamp: Option<u32>) {
        self.open.image_adopted(slot, stamp);
        let adopted = self.view().adopted_for_save(slot);
        if let Some(index) = adopted.slot.index() {
            self.binding = Binding::Bound(index);
        }
        self.file = adopted.file;
        self.dirty = adopted.dirty;
    }

    /// The winner's bytes become the image and the project is bound to the file; LOADED follows. A read the store refuses (busy or any other status) is `Refused`: only a file
    /// that is gone (`E_NOT_FOUND`) or no longer the one the listing checked (it fails the checks, or its header is another) is `Vanished`.
    pub(super) fn load_file<E: Env + ?Sized>(
        &mut self,
        env: &mut E,
        buffer: &mut Image,
        slot: u32,
        file: SourceFile,
    ) -> Applied {
        let size = env.read(file.path.as_bytes(), &mut buffer.0);
        if size == E_NOT_FOUND {
            return Applied::Vanished;
        }
        if size < 0 {
            return Applied::Refused(size);
        }
        match dkp::check(&buffer.0[..(size as usize).min(AREA)], env.device()) {
            Ok(head) if size as usize <= AREA && head == file.head => {}
            _ => return Applied::Vanished,
        }
        self.install(env, buffer);
        self.bind(slot, Some(file), false);
        let mut modules = 0;
        for _ in dkp::modules(&self.live.0) {
            modules += 1;
        }
        env.log(
            logk::PROJECT_LOADED,
            [slot, file.head.used, modules, file.head.counter, 0],
        );
        Applied::Done
    }

    /// The slot becomes current with an empty image; LOADED follows, and when a file of the slot was refused (`ignored`) one IGNORED event and one warning.
    pub(super) fn bind_empty<E: Env + ?Sized>(
        &mut self,
        env: &mut E,
        buffer: &mut Image,
        slot: u32,
        record: &SlotRecord,
        ignored: Option<Ignore>,
    ) {
        dkp::reset(
            &mut buffer.0,
            env.device(),
            slot as u8,
            &record.name,
            record.stamp,
        );
        self.install(env, buffer);
        self.bind(slot, None, ignored.is_some());
        env.log(logk::PROJECT_LOADED, [slot, 0, 0, 0, 0]);
        if let Some(reason) = ignored {
            env.log(logk::PROJECT_IGNORED, [slot, reason as u32, 0, 0, 0]);
            env.toast(reason as u32);
        }
    }

    /// The slot becomes current (its image was installed): from `file`, or with an empty image (`None`; `ignored` says a file of the slot was refused).
    pub(super) fn bind(&mut self, slot: u32, file: Option<SourceFile>, ignored: bool) {
        self.binding = Binding::Bound(slot);
        self.open.image_installed(Some(slot));
        self.file = file;
        self.dirty = false;
        self.ignored = ignored;
    }

    /// No current project: an empty image is installed and the scope is off. (Module writes go to the settings record only.)
    pub(super) fn unbind<E: Env + ?Sized>(
        &mut self,
        env: &mut E,
        buffer: &mut Image,
        binding: Binding,
    ) {
        dkp::reset(&mut buffer.0, env.device(), 0, &[0; 16], 0);
        self.install(env, buffer);
        if let Binding::None = binding {
            self.open.image_installed(None);
        } else {
            self.open.image_dropped();
        }
        self.binding = binding;
        self.file = None;
        self.dirty = false;
        self.ignored = false;
    }

    /// The stock setter got a value that is no slot (-1 or the live mirror): no current project; LOADED carries that value.
    pub fn leave<E: Env + ?Sized>(&mut self, env: &mut E, buffer: &mut Image, setter_value: u32) {
        self.unbind(env, buffer, Binding::None);
        env.log(logk::PROJECT_LOADED, [setter_value, 0, 0, 0, 0]);
    }

    /// The store refused the load of `slot`: no current project, as for `leave`, and the slot is remembered as a failed load (`Binding::LoadFailed`) with its next quiet retry
    /// `LOAD_RETRY_MS` after `now`. A second failure of the same slot only moves the retry.
    pub fn fail_load<E: Env + ?Sized>(
        &mut self,
        env: &mut E,
        buffer: &mut Image,
        slot: u32,
        now: u32,
    ) {
        let binding = Binding::LoadFailed {
            slot,
            retry_at: now.wrapping_add(LOAD_RETRY_MS),
        };
        if self.binding.failed_slot() == Some(slot) {
            self.binding = binding;
        } else {
            self.unbind(env, buffer, binding);
        }
    }

    /// The file that was refused is gone (archived): the project is no longer ignored.
    pub fn clear_ignored(&mut self) {
        self.ignored = false;
    }
}
