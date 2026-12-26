//! The collection of one module's builder calls: the effects, their pages and knobs, in the room the load lent.
use crate::image::{KIND_EFFECT, SERVICE_EFFECT};
use dkrt_abi::dsp::MAX_FX;
use dkrt_abi::keys::KeysCopy;
use dkrt_sdk::*;
use dkrt_svc_rows::builder::{fail, find, len_of, put_text, Gate};
use dkrt_svc_rows::Carver;

pub(crate) const TEXT: usize = 24;
/// The characters of an effect's short name (the tab label of its page record).
pub(crate) const FX_SHORT: usize = 3;
pub const FX_KNOBS: usize = 7;
/// The most parameters of one module: every effect of a chain with a full page (`MAX_FX` effects, `FX_KNOBS` knobs each).
pub(crate) const MAX_PA: usize = MAX_FX * FX_KNOBS;
pub const ROUTE_MASTER: u32 = dkheader::page::DK_ROUTE_MASTER;
pub const ROUTE_SEND: u32 = dkheader::page::DK_ROUTE_SEND;
/// `DK_BIPOLAR` of the display kind of `dk_fx_page_add_param` (`DK_PERCENT` is 1).
pub(crate) const DK_BIPOLAR: u32 = 2;

#[derive(Clone, Copy)]
pub struct CFx {
    /// the effect's index in the module (`DK_FX_ID_<ID>`): the position of its id in the keys table, the ordinal of its effect record
    pub index: u32,
    pub name: [u8; TEXT],
    pub short: [u8; TEXT],
    pub routes_set: bool,
    pub allowed: u32,
    pub def: u32,
    /// the MIX knob default 0 to 127 (`dk_fx_set_mix`)
    pub mix: u32,
    pub page: i32,
}
#[derive(Clone, Copy)]
pub struct CPage {
    pub owner: u8,
    pub name: [u8; TEXT],
    /// the tab label of the page record (`short_name` of `dk_fx_add_page`)
    pub short: [u8; TEXT],
}
#[derive(Clone, Copy)]
pub struct CParam {
    pub page: u8,
    pub name: [u8; 32],
    pub short: [u8; 16],
    /// display kind and the float bits
    pub kind: u32,
    pub fmin: u32,
    pub fmax: u32,
    pub fdef: u32,
    /// the module's `dk_glyph` of the knob (an address in its image, 0: none; `dk_fx_param_set_glyph`)
    pub glyph: u32,
}

pub(crate) const F0: CFx = CFx {
    index: 0,
    name: [0; TEXT],
    short: [0; TEXT],
    routes_set: false,
    allowed: 0,
    def: 0,
    mix: 127,
    page: -1,
};
pub(crate) const G0: CPage = CPage {
    owner: 0,
    name: [0; TEXT],
    short: [0; TEXT],
};
pub(crate) const P0: CParam = CParam {
    page: 0,
    name: [0; 32],
    short: [0; 16],
    kind: 0,
    fmin: 0,
    fmax: 0,
    fdef: 0,
    glyph: 0,
};

/// What `init` declared of the effects. The arrays are slices of the load scratch block (`CollectionSize::lay`): a module has as many effects as its header table lists keys, one page
/// each and `FX_KNOBS` knobs a page. A call past the room is `E_DECL_FULL`, kept for the commit. A handle is the address of an element of one of them.
pub struct Build {
    pub err: i32,
    pub fxs: &'static mut [CFx],
    pub nf: usize,
    pub pages: &'static mut [CPage],
    pub np: usize,
    pub params: &'static mut [CParam],
    pub nparam: usize,
    /// The collection was filled from the module's declaration tables, not by builder calls.
    pub declared: bool,
}

/// The room of one module's collection: the effects its header table lists, a page each and the knobs of a page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CollectionSize {
    pub fxs: usize,
    pub pages: usize,
    pub params: usize,
}

impl CollectionSize {
    /// The room a module with the header table `keys` gets (`Records::scratch_bytes`, `Records::begin`: one function, so the block is the size the collection is laid for).
    pub fn of(keys: &KeysCopy) -> CollectionSize {
        let fxs = keys.keys_of(SERVICE_EFFECT, KIND_EFFECT).len().min(MAX_FX);
        CollectionSize {
            fxs,
            pages: fxs,
            params: fxs * FX_KNOBS,
        }
    }

    /// Every slot of the largest chain: what a host test of the collection fills.
    pub const fn slots() -> CollectionSize {
        CollectionSize {
            fxs: MAX_FX,
            pages: MAX_FX,
            params: MAX_PA,
        }
    }

    /// The bytes of load scratch the collection needs.
    pub fn bytes(&self) -> usize {
        let mut sizing = Carver::sizing();
        // SAFETY: a sizing carver reads and writes nothing
        unsafe { self.lay(&mut sizing) };
        sizing.used()
    }

    /// An empty collection over the arrays taken from `carver`, in the order the sizing counts them. An array the carver has no room for is empty, so a call that needs it is
    /// refused.
    ///
    /// # Safety
    /// `carver` was made over a block that stays valid until the collection's `end` (`Carver::over_raw`).
    pub unsafe fn lay(&self, carver: &mut Carver<'static>) -> Build {
        // all-zero bytes are a valid element of each (integers and flags)
        Build {
            fxs: carver.take::<CFx>(self.fxs),
            pages: carver.take::<CPage>(self.pages),
            params: carver.take::<CParam>(self.params),
            ..Build::empty()
        }
    }
}

impl Build {
    /// A collection with no room: the state outside a module's `init`.
    pub const fn empty() -> Build {
        Build {
            err: 0,
            fxs: &mut [],
            nf: 0,
            pages: &mut [],
            np: 0,
            params: &mut [],
            nparam: 0,
            declared: false,
        }
    }

    /// Nothing was declared.
    pub fn is_empty(&self) -> bool {
        self.nf + self.np + self.nparam == 0
    }

    pub(super) fn fail(&mut self, e: i32) {
        fail(&mut self.err, e);
    }

    /// # Safety
    /// `name` and `short` are null or point to texts readable up to their NUL or the field length, whichever comes first.
    pub unsafe fn add_fx(
        &mut self,
        gate: &Gate,
        index: u32,
        name: *const u8,
        short: *const u8,
    ) -> *mut u8 {
        if self.nf >= self.fxs.len() {
            self.fail(E_DECL_FULL);
            return gate.placeholder();
        }
        let i = self.nf;
        let mut f = F0;
        f.index = index;
        let mut e = 0;
        unsafe {
            put_text(&mut f.name, name, &mut e);
            put_text(&mut f.short, short, &mut e);
        }
        if len_of(&f.short) > FX_SHORT {
            e = E_FORMAT; // the effect record's tab label holds 3 characters: refused, not cut
        }
        self.fail(e);
        self.fxs[i] = f;
        self.nf += 1;
        &mut self.fxs[i] as *mut CFx as *mut u8
    }

    /// # Safety
    /// `f` is only compared; `name` and `short` are null or point to texts readable up to their NUL or the field length, whichever comes first.
    pub unsafe fn fx_add_page(
        &mut self,
        gate: &Gate,
        f: *mut u8,
        name: *const u8,
        short: *const u8,
    ) -> *mut u8 {
        let owner = match find(&self.fxs[..self.nf], f) {
            Some(i) => i,
            None => return gate.placeholder(),
        };
        if self.np >= self.pages.len() {
            self.fail(E_DECL_FULL);
            return gate.placeholder();
        }
        let i = self.np;
        let mut g = G0;
        g.owner = owner as u8;
        let mut e = 0;
        unsafe {
            put_text(&mut g.name, name, &mut e);
            put_text(&mut g.short, short, &mut e);
        }
        if len_of(&g.short) > FX_SHORT {
            e = E_FORMAT; // the effect record's tab label holds 3 characters: refused, not cut
        }
        self.fail(e);
        if self.fxs[owner].page >= 0 {
            self.fail(E_FORMAT); // an effect has one page
        } else {
            self.fxs[owner].page = i as i32;
        }
        self.pages[i] = g;
        self.np += 1;
        &mut self.pages[i] as *mut CPage as *mut u8
    }

    /// `dk_fx_page_add_param`. A handle of another service (a machine's page) is an effect parameter on a machine page: refused.
    ///
    /// # Safety
    /// `p` is only compared; `name` and `short` are null or point to texts readable up to their NUL or the field length, whichever comes first.
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn page_add_fx_param(
        &mut self,
        gate: &Gate,
        p: *mut u8,
        name: *const u8,
        short: *const u8,
        kind: u32,
        min: f32,
        max: f32,
        def: f32,
    ) -> *mut u8 {
        let pg = match find(&self.pages[..self.np], p) {
            Some(i) => i,
            None => {
                if gate.foreign(p) {
                    self.fail(E_FORMAT);
                }
                return gate.placeholder();
            }
        };
        if self.nparam >= self.params.len() {
            self.fail(E_DECL_FULL);
            return gate.placeholder();
        }
        let i = self.nparam;
        let mut q = P0;
        q.page = pg as u8;
        q.kind = kind;
        q.fmin = min.to_bits();
        q.fmax = max.to_bits();
        q.fdef = def.to_bits();
        let mut e = 0;
        unsafe {
            put_text(&mut q.name, name, &mut e);
            put_text(&mut q.short, short, &mut e);
        }
        self.fail(e);
        self.params[i] = q;
        self.nparam += 1;
        &mut self.params[i] as *mut CParam as *mut u8
    }

    /// `dk_fx_param_set_glyph`. A handle of another service (a machine's parameter) is refused at the commit.
    pub fn param_glyph(&mut self, gate: &Gate, h: *mut u8, glyph: u32) {
        match find(&self.params[..self.nparam], h) {
            Some(i) => self.params[i].glyph = glyph,
            None => {
                if gate.foreign(h) {
                    self.fail(E_FORMAT);
                }
            }
        }
    }

    /// The glyph of each knob of each effect, by the effect's index in the module and the knob's place in its page (the order the parameters were added): what `apply` registers.
    pub fn glyphs(&self) -> [[u32; FX_KNOBS]; MAX_FX] {
        let mut out = [[0u32; FX_KNOBS]; MAX_FX];
        let mut f = 0;
        while f < self.nf {
            let fx = &self.fxs[f];
            if fx.page >= 0 && (fx.index as usize) < MAX_FX {
                let mut n = 0;
                let mut i = 0;
                while i < self.nparam {
                    if self.params[i].page as i32 == fx.page && n < FX_KNOBS {
                        out[fx.index as usize][n] = self.params[i].glyph;
                        n += 1;
                    }
                    i += 1;
                }
            }
            f += 1;
        }
        out
    }

    pub fn fx_routes(&mut self, f: *mut u8, allowed: u32, def: u32) {
        if let Some(i) = find(&self.fxs[..self.nf], f) {
            self.fxs[i].routes_set = true;
            self.fxs[i].allowed = allowed;
            self.fxs[i].def = def;
        }
    }

    pub fn fx_mix(&mut self, f: *mut u8, def: u32) {
        if let Some(i) = find(&self.fxs[..self.nf], f) {
            self.fxs[i].mix = def.min(127);
        }
    }
}

// ---- the open collection and the placeholder ------------------------------------------------------------------------------------
