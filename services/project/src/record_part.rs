//! `RecordPart`: the one record part a service has registered with the project service, and what is due to it. The service keeps its bytes in the current image (tag 3 and up, opaque to
//! this crate); this owner keeps only who to call and when. It knows no kit, knob or effect, and the part knows no file, stamp or freeze.
//!
//! It also owns the reserve: the bytes of the image the part keeps free for itself, given out as the `Room` that the module list and the settings write within.
//!
//! Lifecycle: `register` (a service gives its tag and its callback; it is called once when a project is current already), `reserve` (the bytes the part keeps free; it changes nothing that is due), `installed` calls after each image that became current (the epoch moved),
//! a `before_freeze` call before a stock save freezes the image (`may_freeze`), and a callback the core refuses because its module left (`fired`: the part is forgotten). The calls are values (`PartCall`) that the
//! file fires outside the owner's borrow, so the part may call back into the service.
use crate::dkp::Room;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::module_callback::ModuleCallback;
use dkrt_sdk::{E_BUSY, E_NOT_FOUND, E_RANGE};

/// The event of `installed`: an image became current (a load, a restart, a clear, a new project, none); also once when a part registers while a project is current.
pub const PART_INSTALLED: u32 = 0;
/// The event of `before_freeze`: a stock save is about to freeze the image; the part brings its bytes in the live image up to date before it is frozen.
pub const PART_BEFORE_FREEZE: u32 = 1;

/// One call to the part, as a value: fire it outside the service's borrow.
#[derive(Clone, Copy)]
pub struct PartCall {
    serial: u32,
    event: u32,
    callback: ModuleCallback,
}

impl PartCall {
    /// The event (`PART_INSTALLED` or `PART_BEFORE_FREEZE`).
    pub fn event(&self) -> u32 {
        self.event
    }

    /// Run the part's callback as its module: `OK`, or `E_NOT_FOUND` when its module is gone (`RecordPart::fired` then forgets it).
    pub fn fire<C: CoreApi>(&self, core: &C) -> i32 {
        self.callback.call(core, self.event)
    }
}

/// Where the `before_freeze` call of a save is, for the image of one epoch.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)] // an explicit tag, so that `Idle` is all zero (the service is a bss static)
enum Freeze {
    Idle,
    /// A save waits for the call.
    Due(u32),
    /// The call was taken: the save may freeze the image of this epoch.
    Called(u32),
}

#[derive(Clone, Copy)]
struct Registration {
    tag: u8,
    /// Which registration it is: a call that ended after another registration took the place is not about the new one.
    serial: u32,
    callback: ModuleCallback,
}

/// The registered part and what is due to it. All-zero bytes are its initial state: nothing registered.
pub struct RecordPart {
    registration: Option<Registration>,
    /// The registrations so far (never reset: `unregister` keeps it).
    registered: u32,
    /// The epoch of the last image the part was told about (or is to be told about).
    told_epoch: u32,
    installed_due: bool,
    freeze: Freeze,
    /// The bytes the part keeps free in the image (0: none); the one fact behind `room`.
    reserve: u32,
}

impl RecordPart {
    pub const fn new() -> RecordPart {
        RecordPart {
            registration: None,
            registered: 0,
            told_epoch: 0,
            installed_due: false,
            freeze: Freeze::Idle,
            reserve: 0,
        }
    }

    /// Register the part `tag` with `callback`. `E_RANGE` for a tag the file's own sections use (below 3), `E_BUSY` while another tag is registered. The same tag again replaces the callback and keeps the reserve.
    /// A project that is current (`bound`, at `epoch`) installs for the part once, each time it registers (a reloaded service needs it).
    pub fn register(&mut self, tag: u8, callback: ModuleCallback, epoch: u32, bound: bool) -> i32 {
        if tag < crate::dkp::TAG_PART_FIRST {
            return E_RANGE;
        }
        if self.registration.is_some_and(|r| r.tag != tag) {
            return E_BUSY;
        }
        self.registered = self.registered.wrapping_add(1);
        self.registration = Some(Registration {
            tag,
            serial: self.registered,
            callback,
        });
        self.told_epoch = epoch;
        self.installed_due = bound;
        0
    }

    /// Keep `bytes` of the image free for the part `tag` (0: none). Nothing becomes due and nothing that is due is taken back. `E_NOT_FOUND` when `tag` is not the registered part.
    pub fn reserve(&mut self, tag: u8, bytes: u32) -> i32 {
        if !self.holds(tag) {
            return E_NOT_FOUND;
        }
        self.reserve = bytes;
        0
    }

    /// The room the module list and the settings may fill: the image less the reserve. A part whose module is gone gives the reserve back.
    pub fn room(&self) -> Room {
        Room::keeping(self.reserve as usize)
    }

    /// Nothing is registered, nothing is due and no reserve is kept (the count of registrations stays).
    fn forget(&mut self) {
        *self = RecordPart {
            registered: self.registered,
            ..RecordPart::new()
        };
    }

    /// Is `tag` the registered part? (The window is for it alone.)
    pub fn holds(&self, tag: u8) -> bool {
        self.registration.is_some_and(|r| r.tag == tag)
    }

    /// An image is current at `epoch`: when it is another one than the part was told about, an install is due.
    pub fn image_installed(&mut self, epoch: u32) {
        if self.registration.is_some() && epoch != self.told_epoch {
            self.told_epoch = epoch;
            self.installed_due = true;
        }
    }

    /// A stock save is next and would freeze the image of `epoch`: may it? `true` with no part, or when the part was called for this image since the last time (that answer is used once).
    /// Otherwise `false` and a `before_freeze` call is due; ask again after the file fired it. The call is made for the image that is current when the save starts, never for one that
    /// a queued load has yet to install.
    pub fn may_freeze(&mut self, epoch: u32) -> bool {
        if self.registration.is_none() {
            return true;
        }
        if self.freeze == Freeze::Called(epoch) {
            self.freeze = Freeze::Idle;
            return true;
        }
        self.freeze = Freeze::Due(epoch);
        false
    }

    /// Is a call due (for a host test that drives the service by hand)?
    pub fn is_due(&self) -> bool {
        self.registration.is_some() && (self.installed_due || matches!(self.freeze, Freeze::Due(_)))
    }

    /// The next call that is due, and it is not due any more: an install first, then a `before_freeze`.
    pub fn take_call(&mut self) -> Option<PartCall> {
        let registration = self.registration?;
        let event = if self.installed_due {
            self.installed_due = false;
            PART_INSTALLED
        } else if let Freeze::Due(epoch) = self.freeze {
            self.freeze = Freeze::Called(epoch);
            PART_BEFORE_FREEZE
        } else {
            return None;
        };
        Some(PartCall {
            serial: registration.serial,
            event,
            callback: registration.callback,
        })
    }

    /// The call ended with `status`. A part whose module is gone (`E_NOT_FOUND`) is forgotten, unless another registered since; the answer says it was.
    pub fn fired(&mut self, call: &PartCall, status: i32) -> bool {
        let same = self.registration.is_some_and(|r| r.serial == call.serial);
        if status == E_NOT_FOUND && same {
            self.forget();
            return true;
        }
        false
    }
}

impl Default for RecordPart {
    fn default() -> Self {
        Self::new()
    }
}
#[cfg(test)]
mod tests;
