//! The `Builder`: the open collection and the gate that says whose `init` is open.
use super::*;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_FX;
use dkrt_svc_rows::builder::Gate;
use dkrt_svc_rows::Carver;

/// The collection of one module's `init` and the gate that says whose `init` is open: the part of the owner `Fx` that the builder calls reach (`Fx::builder`). The calls
/// that name a handle are refused (the placeholder) unless the gate is open for the module whose code runs.
pub struct Builder {
    pub(crate) build: Build,
    pub(crate) gate: Gate,
    /// The glyphs of the knobs of the last commit's effects (`Build::glyphs`), for `apply`: the collection is closed by then.
    pub(crate) glyphs: [[u32; FX_KNOBS]; MAX_FX],
}

impl Builder {
    pub const fn new() -> Builder {
        Builder {
            build: Build::empty(),
            gate: Gate::new(),
            glyphs: [[0; FX_KNOBS]; MAX_FX],
        }
    }

    /// Make the builder at `at`, field by field: nothing of it goes over the stack, and the glyph table is zero bytes.
    ///
    /// # Safety
    /// `at` is valid for one `Builder`.
    pub(crate) unsafe fn make_in(at: *mut Builder) {
        use core::ptr::addr_of_mut;
        addr_of_mut!((*at).build).write(Build::empty());
        addr_of_mut!((*at).gate).write(Gate::new());
        addr_of_mut!((*at).glyphs).write_bytes(0, 1);
    }

    /// The glyphs the last commit's effect `index` gave its knobs (0: none).
    pub fn glyphs_of(&self, index: usize) -> [u32; FX_KNOBS] {
        self.glyphs.get(index).copied().unwrap_or([0; FX_KNOBS])
    }

    /// The placeholder handle of a refused call.
    pub fn placeholder(&self) -> *mut u8 {
        self.gate.placeholder()
    }

    /// The collection (host tests read it).
    pub fn build(&self) -> &Build {
        &self.build
    }

    /// The collection, for a host test that fills it by hand.
    pub fn build_mut(&mut self) -> &mut Build {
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
        self.gate.begin(rec);
    }

    /// Close the collection: later builder calls return the placeholder, and the arrays are dropped (the scratch block goes back to the arena).
    pub fn end(&mut self) {
        self.build = Build::empty();
        self.gate.end();
    }

    // the builder calls (exported by the service file: `dks/src/builder.rs`); a call that names a handle comes from the module whose `init` is open

    /// # Safety
    /// `ctx` is any pointer (the core only compares it); `name` and `short` are C strings or null.
    pub unsafe fn add_fx<C: CoreApi>(
        &mut self,
        core: &C,
        ctx: *mut u8,
        index: u32,
        name: *const u8,
        short: *const u8,
    ) -> *mut u8 {
        if self.gate.open_for(core, ctx) {
            // SAFETY: the caller's contract on `name` and `short` is this method's own.
            unsafe { self.build.add_fx(&self.gate, index, name, short) }
        } else {
            self.placeholder()
        }
    }

    /// # Safety
    /// `f` is any pointer; `name` and `short` are C strings or null.
    pub unsafe fn fx_add_page<C: CoreApi>(
        &mut self,
        core: &C,
        f: *mut u8,
        name: *const u8,
        short: *const u8,
    ) -> *mut u8 {
        if self.gate.open_any(core) {
            // SAFETY: the caller's contract on `name` and `short` is this method's own.
            unsafe { self.build.fx_add_page(&self.gate, f, name, short) }
        } else {
            self.placeholder()
        }
    }

    /// # Safety
    /// `p` is any pointer; `name` and `short` are C strings or null.
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn page_add_fx_param<C: CoreApi>(
        &mut self,
        core: &C,
        p: *mut u8,
        name: *const u8,
        short: *const u8,
        kind: u32,
        min: f32,
        max: f32,
        def: f32,
    ) -> *mut u8 {
        if self.gate.open_any(core) {
            // SAFETY: the caller's contract on `name` and `short` is this method's own.
            unsafe {
                self.build
                    .page_add_fx_param(&self.gate, p, name, short, kind, min, max, def)
            }
        } else {
            self.placeholder()
        }
    }

    pub fn param_glyph<C: CoreApi>(&mut self, core: &C, h: *mut u8, glyph: u32) {
        if self.gate.open_any(core) {
            self.build.param_glyph(&self.gate, h, glyph);
        }
    }

    pub fn fx_routes<C: CoreApi>(&mut self, core: &C, f: *mut u8, allowed: u32, def: u32) {
        if self.gate.open_any(core) {
            self.build.fx_routes(f, allowed, def);
        }
    }

    pub fn fx_mix<C: CoreApi>(&mut self, core: &C, f: *mut u8, def: u32) {
        if self.gate.open_any(core) {
            self.build.fx_mix(f, def);
        }
    }
}

// ---- lowering to records -----------------------------------------------------------------------------------------------------
