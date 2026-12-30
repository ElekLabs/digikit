//! What a module declared of the effects (`Collection`), laid over the load scratch block: each effect and the knobs of its page.
use crate::click::Action;
use crate::image::{KIND_EFFECT, SERVICE_EFFECT};
use dkrt_abi::dsp::MAX_FX;
use dkrt_abi::keys::KeysCopy;
use dkrt_svc_rows::Carver;

pub(crate) const TEXT: usize = 24;
/// The characters of an effect's short name (the tab label of its page record).
pub(crate) const FX_SHORT: usize = 3;
pub const FX_KNOBS: usize = 7;
/// The most parameters of one module: every effect of a chain with a full page (`MAX_FX` effects, `FX_KNOBS` knobs each).
pub(crate) const MAX_PA: usize = MAX_FX * FX_KNOBS;
pub const ROUTE_MASTER: u32 = dkheader::page::DK_ROUTE_MASTER;
pub const ROUTE_SEND: u32 = dkheader::page::DK_ROUTE_SEND;
/// `DK_BIPOLAR` of the display kind of an effect's knob (`DK_PERCENT` is 1).
pub(crate) const DK_BIPOLAR: u32 = 2;

#[derive(Clone, Copy)]
pub struct CFx {
    /// the effect's place in the module's table: the position of its id in the keys table, the ordinal of its effect record
    pub index: u32,
    /// the long name, also the title of the page
    pub name: [u8; TEXT],
    /// the short name, also the tab label of the page
    pub short: [u8; TEXT],
    /// the routes it may run on and the one it starts on (`DK_ROUTE_*`)
    pub allowed: u32,
    pub def: u32,
    /// the MIX knob default 0 to 127
    pub mix: u32,
}
#[derive(Clone, Copy)]
pub struct CParam {
    /// the place of its effect in the collection
    pub fx: u8,
    pub name: [u8; 32],
    pub short: [u8; 16],
    /// display kind and the float bits
    pub kind: u32,
    pub fmin: u32,
    pub fmax: u32,
    pub fdef: u32,
    /// the module's `dk_glyph` of the knob (an address in its image, 0: none)
    pub glyph: u32,
    /// the callback of a click on the knob (`on_click` of the parameter entry) and its argument (`arg`); addresses in the module's image, 0: none
    pub click: Action,
}

pub(crate) const F0: CFx = CFx {
    index: 0,
    name: [0; TEXT],
    short: [0; TEXT],
    allowed: ROUTE_MASTER,
    def: ROUTE_MASTER,
    mix: 127,
};
pub(crate) const P0: CParam = CParam {
    fx: 0,
    name: [0; 32],
    short: [0; 16],
    kind: 0,
    fmin: 0,
    fmax: 0,
    fdef: 0,
    glyph: 0,
    click: Action {
        callback: 0,
        arg: 0,
    },
};

/// What a module declared of the effects. The arrays are slices of the load scratch block (`CollectionSize::lay`): a module has as many effects as its header table lists keys,
/// with `FX_KNOBS` knobs each.
pub struct Collection {
    pub fxs: &'static mut [CFx],
    pub nf: usize,
    pub params: &'static mut [CParam],
    pub nparam: usize,
    /// The collection is filled: the later passes of a commit keep it.
    pub declared: bool,
}

/// The room of one module's collection: the effects its header table lists and the knobs of their pages.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CollectionSize {
    pub fxs: usize,
    pub params: usize,
}

impl CollectionSize {
    /// The room a module with the header table `keys` gets (`Records::scratch_bytes`, `Records::begin`: one function, so the block is the size the collection is laid for).
    pub fn of(keys: &KeysCopy) -> CollectionSize {
        let fxs = keys.keys_of(SERVICE_EFFECT, KIND_EFFECT).len().min(MAX_FX);
        CollectionSize {
            fxs,
            params: fxs * FX_KNOBS,
        }
    }

    /// Every slot of the largest chain: what a host test of the collection fills.
    pub const fn slots() -> CollectionSize {
        CollectionSize {
            fxs: MAX_FX,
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

    /// An empty collection over the arrays taken from `carver`, in the order the sizing counts them. An array the carver has no room for is empty.
    ///
    /// # Safety
    /// `carver` was made over a block that stays valid until the collection's `end` (`Carver::over_raw`).
    pub unsafe fn lay(&self, carver: &mut Carver<'static>) -> Collection {
        // all-zero bytes are a valid element of each (integers and flags)
        Collection {
            fxs: carver.take::<CFx>(self.fxs),
            params: carver.take::<CParam>(self.params),
            ..Collection::empty()
        }
    }
}

impl Collection {
    /// A collection with no room: the state outside a module's load.
    pub const fn empty() -> Collection {
        Collection {
            fxs: &mut [],
            nf: 0,
            params: &mut [],
            nparam: 0,
            declared: false,
        }
    }

    /// Nothing was declared.
    pub fn is_empty(&self) -> bool {
        self.nf == 0
    }

    /// The knobs of effect `f`, in the order of its page.
    pub fn knobs(&self, f: usize) -> impl Iterator<Item = &CParam> {
        self.params[..self.nparam]
            .iter()
            .filter(move |p| usize::from(p.fx) == f)
    }

    /// The glyph of each knob of each effect, by the effect's index in the module and the knob's place in its page: what `apply` registers.
    pub fn glyphs(&self) -> [[u32; FX_KNOBS]; MAX_FX] {
        let mut out = [[0u32; FX_KNOBS]; MAX_FX];
        let mut f = 0;
        while f < self.nf {
            let index = self.fxs[f].index as usize;
            if index < MAX_FX {
                let mut n = 0;
                let mut i = 0;
                while i < self.nparam {
                    if usize::from(self.params[i].fx) == f && n < FX_KNOBS {
                        out[index][n] = self.params[i].glyph;
                        n += 1;
                    }
                    i += 1;
                }
            }
            f += 1;
        }
        out
    }

    /// The click action of each knob of each effect, by the effect's index in the module and the knob's place in its page, as [`Collection::glyphs`]: what `apply` registers.
    pub fn clicks(&self) -> [[Action; FX_KNOBS]; MAX_FX] {
        let mut out = [[Action {
            callback: 0,
            arg: 0,
        }; FX_KNOBS]; MAX_FX];
        let mut f = 0;
        while f < self.nf {
            let index = self.fxs[f].index as usize;
            if index < MAX_FX {
                let mut n = 0;
                let mut i = 0;
                while i < self.nparam {
                    if usize::from(self.params[i].fx) == f && n < FX_KNOBS {
                        out[index][n] = self.params[i].click;
                        n += 1;
                    }
                    i += 1;
                }
            }
            f += 1;
        }
        out
    }
}
