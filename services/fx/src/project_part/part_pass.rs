//! `PartPass`: the UI-loop pass over the project, owned once for both kinds of values. It registers the part, keeps the reserve, and takes what the project service and the stock
//! loader told since the last pass, as one `News` that `knobs` and `sends` work off.
//!
//! What cannot be worked off yet (no project in the firmware) stays noted.
use super::kept::reason;
use super::kits_loaded::{self, KitSet};
use super::notices::{Notice, Notices};
use super::part_bytes::Foreign;
use super::project_kits::ProjectKits;
use super::project_link::{take_events, ProjectLink, BEFORE_FREEZE, INSTALLED, TAG};
use super::stock_act::LastStockAct;
use crate::image::DKRT_FXP_NINIT;
use core::ptr::{addr_of, read_volatile};
use dkrt_abi::core_api::CoreApi;
use dkrt_sdk::logk;

/// The bytes of the image the part keeps free for each entry that fx can write: every kit turned (`1 + 4 + 1 + 1 + 16 + 128 * (1 + 1 + 16)` less the version byte).
pub(crate) const ENTRY_RESERVE: u32 = 2326;

/// What one pass has to work off.
pub(crate) struct News {
    pub(crate) kits: ProjectKits,
    /// An image was installed: the placed effects get its values in all kits.
    pub(crate) installed: bool,
    /// The kits in RAM are as the initialiser built them: nothing of an installed image goes into their send amounts.
    pub(crate) built: bool,
    /// The kits the loader ran on; the install covers them when `installed`.
    pub(crate) loaded: KitSet,
    /// The kits that a kit from a file was copied into: they have no send amounts of their own.
    pub(crate) copied: KitSet,
    /// A save waits: the values go into the part.
    pub(crate) freeze: bool,
}

impl News {
    /// Do the kits hold other values than before: an image was installed, or a kit was loaded or written from a file?
    pub(crate) fn new_values(&self) -> bool {
        self.installed || self.loaded.any() || self.copied.any()
    }
}

/// All-zero bytes are its start state.
pub(crate) struct PartPass {
    registered: bool,
    /// What the project service was last told.
    told_reserve: u32,
    /// The last pass found kits that the stock loader ran on. The save's call comes one pass after the project service saw the save, so a load that stock made in between is this.
    loaded_before: bool,
    /// An effect arrived while the kits could not be reached (no project yet): the next pass that can reach them installs the values, as an `installed` event does.
    install_due: bool,
    act: LastStockAct,
    /// The user was told that the part cannot be read, and is not told again until a pass reads it.
    told_ignored: bool,
}

impl PartPass {
    pub(crate) const fn new() -> Self {
        PartPass {
            registered: false,
            told_reserve: 0,
            loaded_before: false,
            install_due: false,
            act: LastStockAct::new(),
            told_ignored: false,
        }
    }

    /// Register the part with the project service: once, in the file's `init` (the service takes it from nowhere else). A refusal is logged and returned.
    pub(crate) fn register<C: CoreApi>(&mut self, core: &C, link: &dyn ProjectLink) -> i32 {
        let status = register(core, link);
        self.registered = status == 0;
        self.told_reserve = 0;
        status
    }

    /// The part was registered before the owner existed (`register`).
    pub(crate) fn note_registered(&mut self) {
        self.registered = true;
    }

    /// Tell the project service the reserve that `placed` entries need whenever the number changes. It makes nothing due.
    pub(crate) fn reserve(&mut self, link: &dyn ProjectLink, placed: usize) {
        let want = placed as u32 * ENTRY_RESERVE + u32::from(placed > 0);
        if self.registered && want != self.told_reserve && link.reserve(TAG, want) == 0 {
            self.told_reserve = want;
        }
    }

    /// The values of an arrival wait for the kits.
    pub(crate) fn owe_install(&mut self) {
        self.install_due = true;
    }

    /// What there is to work off now, or none while the kits cannot be reached.
    ///
    /// # Safety
    /// The UI task runs it.
    pub(crate) unsafe fn take<C: CoreApi>(
        &mut self,
        core: &C,
        link: &dyn ProjectLink,
        out: &mut Notices,
    ) -> Option<News> {
        let kits = ProjectKits::of(core, link)?;
        let events = take_events();
        let loaded = kits_loaded::take(core);
        let copied = kits_loaded::take_copied(core);
        self.act
            .note(loaded.any(), read_volatile(addr_of!(DKRT_FXP_NINIT)));
        let installed = events & (1 << INSTALLED) != 0 || self.install_due;
        let loaded_since = !installed && (loaded.any() || self.loaded_before);
        self.loaded_before = !installed && loaded.any();
        if installed {
            self.install_due = false;
        }
        let mut freeze = events & (1 << BEFORE_FREEZE) != 0;
        if freeze && loaded_since {
            // stock loaded kits between the save and this pass: they are not the saved project's
            core.log(
                logk::FX_PART,
                logk::F_ERROR,
                [reason::LOADED_SINCE, 0, 0, 0, 0],
            );
            out.push(Notice::NotSaved);
            freeze = false;
        }
        Some(News {
            kits,
            installed,
            built: self.act.built(),
            loaded,
            copied,
            freeze,
        })
    }

    /// Whether the part could be read: that it cannot is said once, until a save or an install reads it again.
    pub(crate) fn note_read<C: CoreApi>(
        &mut self,
        core: &C,
        read: Result<(), Foreign>,
        out: &mut Notices,
    ) {
        if read.is_ok() {
            self.told_ignored = false;
        } else if !self.told_ignored {
            self.told_ignored = true;
            // SAFETY: logging
            unsafe {
                core.log(
                    logk::FX_PART,
                    logk::F_ERROR,
                    [reason::UNREADABLE, 0, 0, 0, 0],
                )
            };
            out.push(Notice::Ignored);
        }
    }
}

/// Register the part with the project service and log a refusal. A call from the file's `init` before the owner exists (`Fx::start_in` refuses the start on a refusal).
pub(crate) fn register<C: CoreApi>(core: &C, link: &dyn ProjectLink) -> i32 {
    let status = link.register(TAG);
    if status != 0 {
        // SAFETY: logging
        unsafe {
            core.log(
                logk::FX_PART,
                logk::F_ERROR,
                [reason::REFUSED, status as u32, 0, 0, 0],
            )
        };
    }
    status
}
