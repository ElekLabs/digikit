//! What `init` declared of the machines: the collected machines, pages and parameters (`Build`), laid over the load scratch block.
use dkrt_sdk::*;
use dkrt_svc_rows::builder::{fail, find, put_text, Gate};

/// The most machines, pages and parameters of one module on any device: the device's own pools (`[limits.max]` machine_rows, machine_pages and param_rows). The collection holds
/// what the module's header counts (`CollectionSize::of`), never more than these: a call past its capacity is the module declaring more than it said it uses (`E_DECL_USES`), or,
/// with the capacity at a pool, more than any device has rows for (`E_DECL_FULL`). A click action belongs to a parameter, so the parameters bound the actions too.
pub const MAX_M: usize = limits::MACHINE_ROWS;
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
}
#[derive(Clone, Copy)]
pub struct CPage {
    pub owner: u8,
    pub name: [u8; TEXT],
    /// the tab label of the page record (`short_name` of `dk_machine_add_page`)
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
    /// `DK_ROLE_*` (`dk_machine_param_set_role`)
    pub role: u32,
    pub click: u32,
    pub click_arg: u32,
    /// the module's `dk_glyph` of the parameter (an address in its image, 0: none; `dk_machine_param_set_glyph`)
    pub glyph: u32,
    /// The parameter this one is bound to (`dk_machine_param_set_bound`): its collection index + 1, 0 for none; `bound_gap`: raw words. The lower parameter is declared first.
    pub bound: u8,
    pub bound_gap: u8,
    /// No LFO may move it (`DK_PARAM_NO_LFO`; only a declared parameter says so).
    pub no_lfo: bool,
}

const M0: CMachine = CMachine {
    index: 0,
    name: [0; TEXT],
    short: [0; TEXT],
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

/// What `init` declared of the machines. The arrays are slices of the load scratch block (`CollectionSize::lay`), so the collection holds what the module said it uses; a handle
/// is the address of an element of one of them. They are valid from `Builder::begin` to `Builder::end`, which every end of the load reaches before the loader frees the block;
/// the gate is closed outside that span, so no call reads them.
pub struct Build {
    pub err: i32,
    pub machines: &'static mut [CMachine],
    pub nm: usize,
    pub pages: &'static mut [CPage],
    pub np: usize,
    pub params: &'static mut [CParam],
    pub nparam: usize,
    /// The collection was filled from the module's declaration tables, not by builder calls.
    pub declared: bool,
    /// Whose `init` is open, and the placeholder handle of a refused call (a handle is the address of an element of the collection, so the placeholder is none).
    pub(super) gate: Gate,
}

impl Build {
    /// A collection with no room and the gate closed: the state outside a module's `init`.
    pub const fn empty() -> Build {
        Build {
            err: 0,
            machines: &mut [],
            nm: 0,
            pages: &mut [],
            np: 0,
            params: &mut [],
            nparam: 0,
            declared: false,
            gate: Gate::new(),
        }
    }

    /// The code of a call past the room of an array of `len` elements when a device's pools hold `pool`: past what the module's header said, or past any device's rows.
    fn full(len: usize, pool: usize) -> i32 {
        if len < pool {
            E_DECL_USES
        } else {
            E_DECL_FULL
        }
    }

    /// The placeholder handle of a refused call.
    pub fn placeholder(&self) -> *mut u8 {
        self.gate.placeholder()
    }

    /// Nothing was declared.
    pub fn is_empty(&self) -> bool {
        self.nm + self.np + self.nparam == 0
    }

    pub(super) fn fail(&mut self, e: i32) {
        fail(&mut self.err, e);
    }

    /// A machine with the module's index `index` and nothing else set: its place, `None` (the refusal kept) without room.
    pub(super) fn push_machine(&mut self, index: u32) -> Option<usize> {
        if self.nm >= self.machines.len() {
            self.fail(Self::full(self.machines.len(), MAX_M));
            return None;
        }
        let i = self.nm;
        self.machines[i] = CMachine { index, ..M0 };
        self.nm += 1;
        Some(i)
    }

    /// An empty page of the machine at `owner`: its place, `None` without room.
    pub(super) fn push_page(&mut self, owner: usize) -> Option<usize> {
        if self.np >= self.pages.len() {
            self.fail(Self::full(self.pages.len(), MAX_PG));
            return None;
        }
        let i = self.np;
        self.pages[i] = CPage {
            owner: owner as u8,
            ..G0
        };
        self.np += 1;
        Some(i)
    }

    /// A parameter of the page at `page` with the default range: its place, `None` without room. More than a page has knobs refuses the commit.
    pub(super) fn push_param(&mut self, page: usize) -> Option<usize> {
        if self.nparam >= self.params.len() {
            self.fail(Self::full(self.params.len(), MAX_PA));
            return None;
        }
        if self.pages[page].nparam as usize >= KNOBS {
            self.fail(E_FORMAT);
        } else {
            self.pages[page].nparam += 1;
        }
        let i = self.nparam;
        self.params[i] = CParam {
            page: page as u8,
            ..P0
        };
        self.nparam += 1;
        Some(i)
    }

    /// `dk_machine_add`: a machine of the open collection.
    ///
    /// # Safety
    /// `name` and `short` are each null or a NUL-terminated string that is readable during the call; a handle argument is only compared, never read.
    pub unsafe fn add_machine(&mut self, index: u32, name: *const u8, short: *const u8) -> *mut u8 {
        let Some(i) = self.push_machine(index) else {
            return self.placeholder();
        };
        let m = &mut self.machines[i];
        let mut e = 0;
        unsafe {
            put_text(&mut m.name, name, &mut e);
            put_text(&mut m.short, short, &mut e);
        }
        self.fail(e);
        &mut self.machines[i] as *mut CMachine as *mut u8
    }

    /// `dk_machine_add_page`: a page of machine `m`.
    ///
    /// # Safety
    /// `name` and `short` are each null or a NUL-terminated string that is readable during the call; a handle argument is only compared, never read.
    pub unsafe fn machine_add_page(
        &mut self,
        m: *mut u8,
        name: *const u8,
        short: *const u8,
    ) -> *mut u8 {
        let owner = match find(&self.machines[..self.nm], m) {
            Some(i) => i,
            None => return self.placeholder(),
        };
        let Some(i) = self.push_page(owner) else {
            return self.placeholder();
        };
        let g = &mut self.pages[i];
        let mut e = 0;
        unsafe {
            put_text(&mut g.name, name, &mut e);
            put_text(&mut g.short, short, &mut e);
        }
        self.fail(e);
        &mut self.pages[i] as *mut CPage as *mut u8
    }

    /// `dk_machine_page_add_param`: `def` is in knob units. A handle of another service (an effect's page) is a machine parameter on an effect page: refused.
    ///
    /// # Safety
    /// `name` and `short` are each null or a NUL-terminated string that is readable during the call; a handle argument is only compared, never read.
    pub unsafe fn page_add_param(
        &mut self,
        p: *mut u8,
        name: *const u8,
        short: *const u8,
        def: u32,
    ) -> *mut u8 {
        let pg = match find(&self.pages[..self.np], p) {
            Some(i) => i,
            None => {
                if self.gate.foreign(p) {
                    self.fail(E_FORMAT);
                }
                return self.placeholder();
            }
        };
        let Some(i) = self.push_param(pg) else {
            return self.placeholder();
        };
        let q = &mut self.params[i];
        q.def = (def as i32).wrapping_mul(256);
        let mut e = 0;
        unsafe {
            put_text(&mut q.name, name, &mut e);
            put_text(&mut q.short, short, &mut e);
        }
        self.fail(e);
        &mut self.params[i] as *mut CParam as *mut u8
    }

    /// `dk_machine_param_set_range`: the range in knob units. The stored word is a signed halfword of 1/256 units, so a range outside -128 ..= 127 is refused at the commit
    /// (`E_FORMAT`), where it would wrap in the word.
    pub fn param_range(&mut self, h: *mut u8, min: u32, max: u32) {
        if let Some(i) = find(&self.params[..self.nparam], h) {
            let (min, max) = (min as i32, max as i32);
            if min < -128 || max > 127 {
                self.fail(E_FORMAT);
                return;
            }
            self.params[i].min = min * 256;
            self.params[i].max = max * 256;
        }
    }

    pub fn param_row(&mut self, h: *mut u8, row: u32) {
        if let Some(i) = find(&self.params[..self.nparam], h) {
            self.params[i].row = row;
        }
    }

    /// `dk_machine_param_set_glyph`: the glyph the parameter's cell draws in place of the stock knob. A handle of another service (an effect's parameter) is refused at the commit.
    pub fn param_glyph(&mut self, h: *mut u8, glyph: u32) {
        match find(&self.params[..self.nparam], h) {
            Some(i) => self.params[i].glyph = glyph,
            None => {
                if self.gate.foreign(h) {
                    self.fail(E_FORMAT);
                }
            }
        }
    }

    /// `dk_machine_param_set_bound`: `lower` stays `gap` raw words below `upper`. Refused at the commit (`E_FORMAT`) for a parameter bound to itself or twice, `lower` declared after
    /// `upper`, or a gap that is 0 or past a byte; a handle that is no parameter of this module changes nothing, as for the other parameter calls.
    pub fn param_bound(&mut self, lower: *mut u8, upper: *mut u8, gap: u32) {
        let params = &self.params[..self.nparam];
        let (Some(a), Some(b)) = (find(params, lower), find(params, upper)) else {
            return;
        };
        self.bind_pair(a, b, gap);
    }

    /// `param_bound` of the parameters at the places `a` and `b`.
    pub(super) fn bind_pair(&mut self, a: usize, b: usize, gap: u32) {
        let params = &self.params[..self.nparam];
        if a >= b || gap == 0 || gap > u8::MAX as u32 || params[a].bound | params[b].bound != 0 {
            self.fail(E_FORMAT);
            return;
        }
        self.params[a].bound = b as u8 + 1;
        self.params[a].bound_gap = gap as u8;
        self.params[b].bound = a as u8 + 1;
    }

    pub fn param_role(&mut self, h: *mut u8, role: u32) {
        if let Some(i) = find(&self.params[..self.nparam], h) {
            self.params[i].role = role;
        }
    }

    pub fn param_latched(&mut self, h: *mut u8) {
        if let Some(i) = find(&self.params[..self.nparam], h) {
            self.params[i].latched = true;
        }
    }

    /// A click action on an effect parameter (a handle of the fx service) is refused at the commit.
    pub fn param_on_click(&mut self, h: *mut u8, f: u32, arg: u32) {
        match find(&self.params[..self.nparam], h) {
            Some(i) => {
                self.params[i].click = f;
                self.params[i].click_arg = arg;
            }
            None => {
                if self.gate.foreign(h) {
                    self.fail(E_FORMAT);
                }
            }
        }
    }

    pub fn page_canvas(&mut self, p: *mut u8, flags: u32, draw: u32, input: u32, arg: u32) {
        if let Some(i) = find(&self.pages[..self.np], p) {
            let g = &mut self.pages[i];
            g.canvas = true;
            g.flags = flags;
            g.draw = draw;
            g.input = input;
            g.arg = arg;
        }
    }

    fn bind(&mut self, p: *mut u8, kind: u32, value: u32, slot: u32) {
        if let Some(i) = find(&self.pages[..self.np], p) {
            self.bind_at(i, kind, value, slot);
        }
    }

    /// Encoder `slot` of the page at `page` holds `value`: a parameter's place (`kind` 1) or a control of the page (2).
    pub(super) fn bind_at(&mut self, page: usize, kind: u32, value: u32, slot: u32) {
        let g = &mut self.pages[page];
        if g.nbind as usize >= 8 || slot >= 8 {
            self.fail(E_FORMAT);
            return;
        }
        let n = g.nbind as usize;
        g.binds[n] = [kind, value, slot];
        g.nbind += 1;
    }

    pub fn page_bind(&mut self, p: *mut u8, prm: *mut u8, slot: u32) {
        match find(&self.params[..self.nparam], prm) {
            Some(i) => self.bind(p, 1, i as u32, slot),
            None => {
                if find(&self.pages[..self.np], p).is_some() {
                    self.fail(E_FORMAT); // a param that is not ours (a placeholder after an earlier error: the error is kept already)
                }
            }
        }
    }

    pub fn page_bind_local(&mut self, p: *mut u8, local: u32, slot: u32) {
        self.bind(p, 2, local, slot);
    }
}
