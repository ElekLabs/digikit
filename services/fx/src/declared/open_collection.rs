//! The `OpenCollection`: the collection of the module that loads and the record it is open for.
use super::*;
use crate::click::Action;
use dkrt_abi::dsp::MAX_FX;
use dkrt_svc_rows::gate::Gate;
use dkrt_svc_rows::Carver;

/// The collection of the module that loads and the record it is open for: the part of the owner `Fx` that the passes of a commit reach (`Fx::open_collection`).
pub struct OpenCollection {
    pub(crate) collection: Collection,
    pub(crate) gate: Gate,
    /// The glyphs of the knobs of the last commit's effects (`Collection::glyphs`), for `apply`: the collection is closed by then.
    pub(crate) glyphs: [[u32; FX_KNOBS]; MAX_FX],
    /// The click actions of the knobs of the last commit's effects (`Collection::clicks`), as `glyphs`.
    pub(crate) clicks: [[Action; FX_KNOBS]; MAX_FX],
}

impl OpenCollection {
    pub const fn new() -> OpenCollection {
        OpenCollection {
            collection: Collection::empty(),
            gate: Gate::new(),
            glyphs: [[0; FX_KNOBS]; MAX_FX],
            clicks: [[Action {
                callback: 0,
                arg: 0,
            }; FX_KNOBS]; MAX_FX],
        }
    }

    /// Make it at `at`, field by field: nothing of it goes over the stack, and the glyph table is zero bytes.
    ///
    /// # Safety
    /// `at` is valid for one `OpenCollection`.
    pub(crate) unsafe fn make_in(at: *mut OpenCollection) {
        use core::ptr::addr_of_mut;
        addr_of_mut!((*at).collection).write(Collection::empty());
        addr_of_mut!((*at).gate).write(Gate::new());
        addr_of_mut!((*at).glyphs).write_bytes(0, 1);
        // all-zero bytes are the start of an `Action` (no callback, no argument)
        addr_of_mut!((*at).clicks).write_bytes(0, 1);
    }

    /// The glyphs the last commit's effect `index` gave its knobs (0: none).
    pub fn glyphs_of(&self, index: usize) -> [u32; FX_KNOBS] {
        self.glyphs.get(index).copied().unwrap_or([0; FX_KNOBS])
    }

    /// The click actions the last commit's effect `index` gave its knobs (none: callback 0), as `glyphs_of`.
    pub fn clicks_of(&self, index: usize) -> [Action; FX_KNOBS] {
        self.clicks
            .get(index)
            .copied()
            .unwrap_or([Action {
                callback: 0,
                arg: 0,
            }; FX_KNOBS])
    }

    /// The collection (host tests read it).
    pub fn collection(&self) -> &Collection {
        &self.collection
    }

    /// The collection, for a host test that fills it by hand.
    pub fn collection_mut(&mut self) -> &mut Collection {
        &mut self.collection
    }

    /// `Records::begin`: forget what an earlier module collected, lay the collection (`size`) over `scratch` and open it for module record `rec`.
    ///
    /// # Safety
    /// `scratch` stays valid, and is `size.bytes()` long (the loader lends exactly the bytes `scratch_bytes` named for the same header table), until `end` or the next `begin`: the
    /// loader frees it after the last phase of the commit, and every end of that load closes the collection first (the commit's `DECLARE` pass, or `detach` of the module).
    pub unsafe fn begin(&mut self, rec: usize, size: &CollectionSize, scratch: &mut [u8]) {
        let mut carver = Carver::over_raw(scratch.as_mut_ptr(), scratch.len());
        self.collection = size.lay(&mut carver);
        self.gate.begin(rec);
    }

    /// Close the collection: the arrays are dropped (the scratch block goes back to the arena).
    pub fn end(&mut self) {
        self.collection = Collection::empty();
        self.gate.end();
    }
}
