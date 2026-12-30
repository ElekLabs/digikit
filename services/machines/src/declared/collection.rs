//! What a module declared of the machines: the collected machines, pages and parameters (`Collection`), laid over the load scratch block.
use dkrt_sdk::*;

/// The most machines, pages and parameters of one module on any device: the device's own pools (machines of `gen_resources::voice_rows`, `[limits.max]` machine_pages and param_rows). The collection holds
/// what the module's header counts (`CollectionSize::of`), never more than these: an entry past its capacity is the module declaring more than it said it uses (`E_DECL_USES`), or,
/// with the capacity at a pool, more than any device has rows for (`E_DECL_FULL`). A click action belongs to a parameter, so the parameters bound the actions too.
pub const MAX_M: usize = crate::gen_resources::voice_rows::MAX;
pub const MAX_PG: usize = limits::MACHINE_PAGES;
pub const MAX_PA: usize = limits::PARAM_ROWS;
// the lowering's plan indexes the parameters with a byte
const _: () = assert!(MAX_PA <= u8::MAX as usize);
pub(super) const TEXT: usize = 24;
pub(super) const KNOBS: usize = limits::PAGE_KNOBS;
pub(super) const KNOB_PARAM: u32 = 0x8000_0000;
pub(super) const POS_END: u32 = 255;

#[derive(Clone, Copy)]
pub struct CMachine {
    /// the machine's index in the module (`DK_MACHINE_ID_<ID>`): the position of its key in the keys table
    pub index: u32,
    pub name: [u8; TEXT],
    pub short: [u8; TEXT],
    /// the machine shows its track's stock sample slot on the device's sample slot knob (`dk_machine_show_sample_slot`)
    pub sample_slot: bool,
}
#[derive(Clone, Copy)]
pub struct CPage {
    pub owner: u8,
    pub name: [u8; TEXT],
    /// the tab label of the page record
    pub short: [u8; TEXT],
    pub canvas: bool,
    pub flags: u32,
    pub draw: u32,
    pub input: u32,
    pub arg: u32,
    pub nbind: u8,
    /// (kind 1 param / 2 local, collection param index or local id, encoder slot)
    pub binds: [[u32; 3]; 8],
    pub nparam: u8,
}
#[derive(Clone, Copy)]
pub struct CParam {
    pub page: u8,
    pub name: [u8; 32],
    pub short: [u8; 16],
    /// raw = unit * 256
    pub min: i32,
    pub max: i32,
    pub def: i32,
    pub row: u32,
    pub latched: bool,
    /// `DK_ROLE_*`
    pub role: u32,
    pub click: u32,
    pub click_arg: u32,
    /// the module's `dk_glyph` of the parameter (an address in its image, 0: none)
    pub glyph: u32,
    /// The parameter this one is bound to (`above` of its entry): its collection index + 1, 0 for none; `bound_gap`: raw words. The lower parameter is declared first.
    pub bound: u8,
    pub bound_gap: u8,
    /// No LFO may move it (`DK_PARAM_NO_LFO`).
    pub no_lfo: bool,
}

const M0: CMachine = CMachine {
    index: 0,
    name: [0; TEXT],
    short: [0; TEXT],
    sample_slot: false,
};
const G0: CPage = CPage {
    owner: 0,
    name: [0; TEXT],
    short: [0; TEXT],
    canvas: false,
    flags: 0,
    draw: 0,
    input: 0,
    arg: 0,
    nbind: 0,
    binds: [[0; 3]; 8],
    nparam: 0,
};
const P0: CParam = CParam {
    page: 0,
    name: [0; 32],
    short: [0; 16],
    min: 0,
    max: 127 * 256,
    def: 0,
    row: 0,
    latched: false,
    role: 0,
    click: 0,
    click_arg: 0,
    glyph: 0,
    bound: 0,
    bound_gap: 0,
    no_lfo: false,
};

/// What a module declared of the machines. The arrays are slices of the load scratch block (`CollectionSize::lay`), so the collection holds what the module said it uses. They are valid from `OpenCollection::begin` to `OpenCollection::end`, which every end of the load reaches before the loader frees the block.
pub struct Collection {
    pub machines: &'static mut [CMachine],
    pub nm: usize,
    pub pages: &'static mut [CPage],
    pub np: usize,
    pub params: &'static mut [CParam],
    pub nparam: usize,
    /// The collection is filled: the later passes of a commit keep it.
    pub declared: bool,
}

impl Collection {
    /// A collection with no room: the state outside a module's load.
    pub const fn empty() -> Collection {
        Collection {
            machines: &mut [],
            nm: 0,
            pages: &mut [],
            np: 0,
            params: &mut [],
            nparam: 0,
            declared: false,
        }
    }

    /// The code of an entry past the room of an array of `len` elements when a device's pools hold `pool`: past what the module's header said, or past any device's rows.
    fn full(len: usize, pool: usize) -> i32 {
        if len < pool {
            E_DECL_USES
        } else {
            E_DECL_FULL
        }
    }

    /// Nothing was declared.
    pub fn is_empty(&self) -> bool {
        self.nm + self.np + self.nparam == 0
    }

    /// Forget what was collected; the arrays stay.
    pub(super) fn clear(&mut self) {
        (self.nm, self.np, self.nparam) = (0, 0, 0);
    }

    /// A machine with the module's index `index` and nothing else set: its place, or the refusal without room.
    pub(super) fn push_machine(&mut self, index: u32) -> Result<usize, i32> {
        if self.nm >= self.machines.len() {
            return Err(Self::full(self.machines.len(), MAX_M));
        }
        let i = self.nm;
        self.machines[i] = M0;
        self.machines[i].index = index;
        self.nm += 1;
        Ok(i)
    }

    /// `dk_machine_show_sample_slot`: a handle that is not a machine of this build does nothing (a placeholder after an earlier error).
    pub fn machine_sample_slot(&mut self, m: *mut u8) {
        for mc in self.machines[..self.nm].iter_mut() {
            if core::ptr::from_mut(mc).cast::<u8>() == m {
                mc.sample_slot = true;
            }
        }
    }

    /// An empty page of the machine at `owner`: its place, or the refusal without room.
    pub(super) fn push_page(&mut self, owner: usize) -> Result<usize, i32> {
        if self.np >= self.pages.len() {
            return Err(Self::full(self.pages.len(), MAX_PG));
        }
        let i = self.np;
        self.pages[i] = G0;
        self.pages[i].owner = owner as u8;
        self.np += 1;
        Ok(i)
    }

    /// A parameter of the page at `page` with the default range: its place, or the refusal without room. More than a page has knobs is refused too.
    pub(super) fn push_param(&mut self, page: usize) -> Result<usize, i32> {
        if self.nparam >= self.params.len() {
            return Err(Self::full(self.params.len(), MAX_PA));
        }
        if self.pages[page].nparam as usize >= KNOBS {
            return Err(E_FORMAT);
        }
        self.pages[page].nparam += 1;
        let i = self.nparam;
        self.params[i] = P0;
        self.params[i].page = page as u8;
        self.nparam += 1;
        Ok(i)
    }

    /// `param_bound` of the parameters at the places `a` and `b`.
    pub(super) fn bind_pair(&mut self, a: usize, b: usize, gap: u32) -> Result<(), i32> {
        let params = &self.params[..self.nparam];
        if a >= b || gap == 0 || gap > u8::MAX as u32 || params[a].bound | params[b].bound != 0 {
            return Err(E_FORMAT);
        }
        self.params[a].bound = b as u8 + 1;
        self.params[a].bound_gap = gap as u8;
        self.params[b].bound = a as u8 + 1;
        Ok(())
    }

    /// Encoder `slot` of the page at `page` holds `value`: a parameter's place (`kind` 1) or a control of the page (2).
    pub(super) fn bind_at(
        &mut self,
        page: usize,
        kind: u32,
        value: u32,
        slot: u32,
    ) -> Result<(), i32> {
        let g = &mut self.pages[page];
        if g.nbind as usize >= 8 || slot >= 8 {
            return Err(E_FORMAT);
        }
        let n = g.nbind as usize;
        g.binds[n] = [kind, value, slot];
        g.nbind += 1;
        Ok(())
    }
}
