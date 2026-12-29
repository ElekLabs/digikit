//! The pool of module screens: the owner of the four slots.
//!
//! Life of a slot: FREE, then OPEN (the firmware view is on the stack; OPENING first when a key callback opened it: the push waits for the key release), then CLOSING (a close was asked, the firmware has not
//! removed the view yet), then FREE again when the firmware reports the view gone. A slot is not reused before that, because the firmware may still call draw or key of the view until the sweep.
//! The verbs are one file each in `view_pool/`.

mod chords;
mod close;
mod close_owner;
mod draw;
mod encoder;
mod gone;
mod key;
mod open;
mod poll;
mod probe_led;
mod route;
mod toggle;
mod top_page;

use crate::key_defer::KeyDefer;
use crate::slot_index::SlotIndex;
use crate::view_firmware::ViewFirmware;
use crate::view_handle::ViewHandle;
use crate::view_slot::ViewSlot;
use core::cell::Cell;
use core::ffi::c_void;

/// The pool. A pool that was never initialised has no firmware table, and every verb does nothing.
pub struct ViewPool {
    slots: [ViewSlot; 4],
    /// Inside the delivery of a synthetic up (`route`): a view cannot be opened then.
    synthetic: Cell<u32>,
    fw: Cell<*const ViewFirmware>,
    /// The actions that wait for a key release, shared with the text input.
    defer: Cell<*const KeyDefer>,
}

impl ViewPool {
    pub const fn new() -> Self {
        Self {
            slots: [
                ViewSlot::new(),
                ViewSlot::new(),
                ViewSlot::new(),
                ViewSlot::new(),
            ],
            synthetic: Cell::new(0),
            fw: Cell::new(core::ptr::null()),
            defer: Cell::new(core::ptr::null()),
        }
    }

    /// Starts the pool over `fw` and `defer`, which the caller keeps alive for as long as the pool is used; every slot is free. Without both the pool stays idle.
    pub fn init(&self, fw: *const ViewFirmware, defer: *const KeyDefer) {
        self.fw.set(fw);
        self.defer.set(defer);
        self.synthetic.set(0);
        for slot in SlotIndex::ALL {
            self.slot(slot).reset();
        }
    }

    /// Whether `init` has given the pool its firmware table.
    pub fn is_ready(&self) -> bool {
        !self.fw.get().is_null()
    }

    fn slot(&self, slot: SlotIndex) -> &ViewSlot {
        &self.slots[slot.position()]
    }

    /// The firmware table and the defer queue, or `None` for a pool that was not initialised.
    fn link(&self) -> Option<(&ViewFirmware, &KeyDefer)> {
        // SAFETY: `init` stored a table and a queue that its caller keeps alive while the pool is used; both are only read through shared references.
        unsafe { Some((self.fw.get().as_ref()?, self.defer.get().as_ref()?)) }
    }

    /// The slot a handle names, or `None` for a handle that is zero, out of range, or of an earlier use of its slot.
    fn view_of(&self, handle: ViewHandle) -> Option<(SlotIndex, &ViewSlot)> {
        let slot = handle.slot()?;
        let view = self.slot(slot);
        (handle == ViewHandle::new(view.count(), slot)).then_some((slot, view))
    }

    /// The argument that a deferred action gets back as its `ctx`.
    fn ctx(&self) -> *mut c_void {
        core::ptr::from_ref(self).cast_mut().cast()
    }
}

impl Default for ViewPool {
    fn default() -> Self {
        Self::new()
    }
}
