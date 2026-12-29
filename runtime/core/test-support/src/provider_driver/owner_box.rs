//! The owner object a test starts without a row, with the placement that goes with it.
use crate::address_map::AddressMap;
use crate::FakeCore;
use core::mem::ManuallyDrop;
use core::ops::{Deref, DerefMut};
use std::rc::Rc;

/// An owner object started by [`start_boxed`](super::start_boxed): it derefs to `P`, and the box itself cannot be moved out of (`*owner` does not compile), so the object stays at the
/// address the core placed it at. A test can still replace the contents through `&mut P` (`mem::replace`); that is the test moving the value, not the box. Dropping it runs `P`'s own
/// `Drop` first (which may still ask for its own device address), then ends the placement, as `Provider::stop` of a row does, then frees the memory, so memory the allocator hands
/// out again is never taken for the old object.
pub struct OwnerBox<P> {
    boxed: Box<ManuallyDrop<P>>,
    addresses: Rc<AddressMap>,
}

impl<P> OwnerBox<P> {
    pub(super) fn new(boxed: Box<P>, core: &FakeCore) -> Self {
        // SAFETY: `ManuallyDrop<P>` has the layout of `P`; `drop` below drops the value once
        let boxed = unsafe { Box::from_raw(Box::into_raw(boxed) as *mut ManuallyDrop<P>) };
        OwnerBox {
            boxed,
            addresses: core.address_map(),
        }
    }
}

impl<P> Deref for OwnerBox<P> {
    type Target = P;
    fn deref(&self) -> &P {
        &self.boxed
    }
}

impl<P> DerefMut for OwnerBox<P> {
    fn deref_mut(&mut self) -> &mut P {
        &mut self.boxed
    }
}

impl<P> Drop for OwnerBox<P> {
    fn drop(&mut self) {
        let at = &mut *self.boxed as *mut ManuallyDrop<P> as *mut u8;
        // SAFETY: dropped here once; the box then frees the memory without dropping it again
        unsafe { ManuallyDrop::drop(&mut self.boxed) };
        self.addresses.release(at);
    }
}
