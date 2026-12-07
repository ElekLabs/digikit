//! The builder of the owner: the collection of the module in `init` (with its gate) and the callback arguments the last commit wrote.
use super::*;
use core::ptr::addr_of_mut;
use dkrt_svc_rows::Carver;

/// The state of the builder calls (one module is in `init` at a time): the collection (its gate tells whose `init` is open) and the callback arguments of the section the last
/// commit wrote (`apply` reads them). The owner holds it. The collection's arrays are slices of the load scratch block the loader lends from `begin` to `end`; zero bytes are not its
/// start state (a slice is never null, the gate is closed at `u32::MAX`), so `Builder::init` writes it in place.
pub struct Builder {
    pub(super) build: Build,
    pub(super) args: Option<ApplyArgs>,
}

impl Default for Builder {
    fn default() -> Builder {
        Builder::new()
    }
}

impl Builder {
    /// A builder with nothing collected, no room and the gate closed.
    pub const fn new() -> Builder {
        Builder {
            build: Build::empty(),
            args: None,
        }
    }

    /// The start state written where it lives (a start in a cell): no room, the gate closed.
    ///
    /// # Safety
    /// `at` points at memory for a `Builder` that holds nothing that needs a drop (all zero bytes, as a fresh cell).
    pub unsafe fn init(at: *mut Builder) {
        addr_of_mut!((*at).build).write(Build::empty());
        addr_of_mut!((*at).args).write(None);
    }

    /// The placeholder handle of a refused call.
    pub fn placeholder(&self) -> *mut u8 {
        self.build.placeholder()
    }

    /// The collection (host tests read it).
    pub fn build(&mut self) -> &mut Build {
        &mut self.build
    }

    /// `Records::begin`: forget what an earlier module collected, lay the collection (`size`) over `scratch` and open it for module record `rec`.
    ///
    /// # Safety
    /// `scratch` stays valid, and is `size.bytes()` long (the loader lends exactly the bytes `scratch_bytes` named for the same header table), until `end` or the next `begin`: the
    /// loader frees it after the last phase of the commit, and every end of that load closes the collection first (the commit's `DECLARE` pass, or `detach` of the module).
    pub unsafe fn begin(&mut self, rec: usize, size: &CollectionSize, scratch: &mut [u8]) {
        let mut carver = Carver::over_raw(scratch.as_mut_ptr(), scratch.len());
        self.build = size.lay(&mut carver);
        self.args = None;
        self.build.gate.begin(rec);
    }

    /// Close the collection: later builder calls return the placeholder, and the arrays are dropped (the scratch block goes back to the arena).
    pub fn end(&mut self) {
        self.build = Build::empty();
    }

    /// The callback arguments of the section the last commit wrote.
    pub fn args(&self) -> Option<&ApplyArgs> {
        self.args.as_ref()
    }

    /// The arguments a commit would have kept: the host test of `apply` has no commit before its attach.
    #[cfg(any(test, feature = "test-support"))]
    pub fn set_args_for_test(&mut self, args: ApplyArgs) {
        self.args = Some(args);
    }
}
