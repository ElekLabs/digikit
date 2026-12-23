//! The owner object a test starts without a row, with the placement that goes with it.
use crate::address_map::AddressMap;
use crate::FakeCore;
use core::ops::{Deref, DerefMut};
use std::rc::Rc;

/// An owner object started by [`start_boxed`](super::start_boxed): it derefs to `P` and cannot be moved out of, so it stays at the address the core placed it at for as long as
/// the test uses it. Dropping it ends the placement, as `Provider::stop` of a row does, so memory the allocator hands out again is never taken for the old object.
pub struct OwnerBox<P> {
    boxed: Box<P>,
    addresses: Rc<AddressMap>,
}

impl<P> OwnerBox<P> {
    pub(super) fn new(boxed: Box<P>, core: &FakeCore) -> Self {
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
        self.addresses
            .release(&mut *self.boxed as *mut P as *mut u8);
    }
}
