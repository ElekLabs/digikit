//! What a module's `init` can do in the suite: its builder calls and `dk_record_add`.
use super::*;

/// What a module's `init` can do: its builder calls (through the service's `build::*`, with `core` and `ctx`) and `dk_record_add`.
pub struct Init<'a> {
    pub core: &'a FakeCore,
    /// The module record the module loads into.
    pub rec: usize,
    pub(crate) kinds: &'static [(u32, u32)],
    pub(crate) records: Vec<(u32, Vec<u8>)>,
    pub(crate) err: i32,
    /// The placed image of the module's declaration tables and its `EXPORTS` items (`declare`); both empty for a module of builder calls only.
    pub(crate) image: Vec<u8>,
    pub(crate) exports: Vec<u8>,
}

impl Init<'_> {
    /// The context pointer the module passes to its builder calls (`dk_module_ctx *`); the fake core maps any context to the running module.
    pub fn ctx(&self) -> *mut u8 {
        4 as *mut u8
    }

    /// The device address the module's image is placed at: what a pointer of its tables is relative to.
    pub const BASE: u32 = super::lifecycle::BASE;

    /// The module's declaration tables: its image placed at `Init::BASE` and the `EXPORTS` items of its header table. The services read them at the commit.
    pub fn declare(&mut self, image: Vec<u8>, exports: Vec<u8>) {
        self.image = image;
        self.exports = exports;
    }

    /// `dk_record_add`: a generic record of one of the service's kinds. The first error is kept and refuses the commit, as the collector does.
    pub fn record(&mut self, kind: u32, body: &[u8]) -> i32 {
        let want = self
            .kinds
            .iter()
            .find(|k| k.0 == kind)
            .map(|k| k.1 & !dkrt_sdk::records::KIND_FLAGS);
        let r = match want {
            Some(l) if l as usize == body.len() + 8 => OK,
            _ => E_FORMAT,
        };
        if r != OK {
            if self.err == 0 {
                self.err = r;
            }
            return r;
        }
        self.records.push((kind, body.to_vec()));
        OK
    }
}
