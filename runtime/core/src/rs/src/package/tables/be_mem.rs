use core::cell::RefCell;
use dkrt_abi::mem::FwMem;
use std::collections::BTreeMap;
use std::vec::Vec;

/// A big-endian byte memory for host tests of the tables: words, halfwords and bytes are views of the same bytes, as on the ColdFire (the host's own memory is little endian, so a word
/// written whole and a byte read back would disagree). An address nothing was loaded at reads 0.
#[derive(Default)]
pub(crate) struct BeMem {
    bytes: RefCell<BTreeMap<u32, u8>>,
}

impl BeMem {
    pub(crate) fn new() -> BeMem {
        BeMem::default()
    }

    /// Puts `data` at `at`.
    pub(crate) fn load(&self, at: u32, data: &[u8]) {
        let mut m = self.bytes.borrow_mut();
        for (i, b) in data.iter().enumerate() {
            m.insert(at + i as u32, *b);
        }
    }

    /// The `n` bytes at `at`.
    pub(crate) fn read(&self, at: u32, n: u32) -> Vec<u8> {
        let m = self.bytes.borrow();
        (0..n)
            .map(|i| m.get(&(at + i)).copied().unwrap_or(0))
            .collect()
    }

    fn put(&self, at: u32, data: &[u8]) {
        self.load(at, data)
    }
}

impl FwMem for BeMem {
    unsafe fn rd(&self, a: u32) -> u32 {
        u32::from_be_bytes(self.read(a, 4).try_into().unwrap())
    }
    unsafe fn wr(&self, a: u32, v: u32) {
        self.put(a, &v.to_be_bytes())
    }
    unsafe fn rd8(&self, a: u32) -> u32 {
        self.read(a, 1)[0] as u32
    }
    unsafe fn wr8(&self, a: u32, v: u32) {
        self.put(a, &[v as u8])
    }
    unsafe fn rd16(&self, a: u32) -> i32 {
        i16::from_be_bytes(self.read(a, 2).try_into().unwrap()) as i32
    }
    unsafe fn wr16(&self, a: u32, v: i32) {
        self.put(a, &(v as u16).to_be_bytes())
    }
    unsafe fn wr_half(&self, a: u32, v: u32) {
        self.put(a, &(v as u16).to_be_bytes())
    }
    unsafe fn call(&self, a: u32, _: &[usize]) -> usize {
        panic!("the host memory runs no ColdFire code (call at {a:#x})")
    }
}
