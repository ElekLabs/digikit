//! A chip of plain words for the tests: what was written, in order.
use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::pit::Regs;

#[derive(Default)]
pub struct FakeRegs {
    words: RefCell<BTreeMap<u32, u32>>,
    log: RefCell<Vec<(u32, u32)>>,
}

impl FakeRegs {
    pub fn set(&self, at: u32, value: u32) {
        self.words.borrow_mut().insert(at, value);
    }
    pub fn get(&self, at: u32) -> u32 {
        self.words.borrow().get(&at).copied().unwrap_or(0)
    }
    pub fn writes(&self) -> Vec<(u32, u32)> {
        self.log.borrow().clone()
    }
    pub fn forget(&self) {
        self.log.borrow_mut().clear();
    }
    fn write(&self, at: u32, value: u32) {
        self.log.borrow_mut().push((at, value));
        self.set(at, value);
    }
}

impl Regs for FakeRegs {
    fn read8(&self, at: u32) -> u8 {
        self.get(at) as u8
    }
    fn read16(&self, at: u32) -> u16 {
        self.get(at) as u16
    }
    fn read32(&self, at: u32) -> u32 {
        self.get(at)
    }
    fn write8(&self, at: u32, value: u8) {
        self.write(at, value.into());
    }
    fn write16(&self, at: u32, value: u16) {
        self.write(at, value.into());
    }
    fn write32(&self, at: u32, value: u32) {
        self.write(at, value);
    }
}
