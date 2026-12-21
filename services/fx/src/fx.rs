//! The owner object of the `fx` service. It owns the rows of the effect chain (`Effects`: who holds each row, its route and the routes it may take; `DspRows`: the words published to the
//! DSP), the collection of one module's builder calls (`Builder`) and what the effect guard has logged (`FxGuard`). The effect pages and the send cells are tables the service keeps by name
//! (`image::DKRT_FXP*`, `sends::DKRT_FXS`: see README.md for the reader of each); they ask `Effects` for the owner of a row.
//! `Provider` (`start`, `detach`), `Ticker`, `Reentry` and `Describe` are here, in one block each; `fx/provider.rs` holds the parts.
use crate::declared::Builder;
use crate::dsp_guard::FxGuard;
use crate::dsp_rows::DspRows;
use crate::effects::Effects;
use crate::image::RowTables;
use crate::knobs::Knobs;
use crate::route_menu::Routing;
use crate::sends::Sends;
use core::mem::MaybeUninit;
use core::ptr::addr_of_mut;
use dkrt_abi::core_api::CoreApi;

/// The fx service: no row held, nothing collected, nothing logged. The file's cell holds the one instance (`Provider::start_in`).
pub struct Fx {
    effects: Effects,
    dsp: DspRows,
    sends: Sends,
    knobs: Knobs,
    builder: Builder,
    guard: FxGuard,
    routing: Routing,
    /// The UI handle the FX ROUTING row was added with (0: the image has no UI, or the row was refused).
    ui: usize,
}

impl Fx {
    /// Make the owner in `slot`, in place: all-zero bytes are the state of `effects`, `dsp` and `guard` (no row held, no word published, nothing logged), and the fields that start
    /// otherwise are written after them. Nothing of the state goes over the stack.
    pub(crate) fn make_in(slot: &mut MaybeUninit<Fx>, ui: usize, tables: RowTables) {
        let at = slot.as_mut_ptr();
        // SAFETY: `at` is valid for one `Fx`; the written fields are the ones whose start is not all-zero bytes
        unsafe {
            at.write_bytes(0, 1);
            Builder::make_in(addr_of_mut!((*at).builder));
            addr_of_mut!((*at).routing).write(Routing::new());
            (*at).sends.bind(tables.sends);
            (*at).knobs.bind(tables.knobs);
            addr_of_mut!((*at).ui).write(ui);
        }
    }

    /// An owner with no row held, nothing collected and nothing logged, and no table bound (`start` binds it). A host test makes one this way; the file's `start_in` makes
    /// it in its cell.
    pub fn new() -> Fx {
        let mut slot = MaybeUninit::<Fx>::uninit();
        Fx::make_in(&mut slot, 0, RowTables::closed());
        // SAFETY: `make_in` wrote every field
        unsafe { slot.assume_init() }
    }

    /// The collection of the module whose `init` is open: the builder calls of the service file reach it here.
    pub fn builder(&mut self) -> &mut Builder {
        &mut self.builder
    }

    /// What the FX ROUTING steps keep between two popups, and the UI handle they show them with (0: none).
    pub fn routing(&mut self) -> (&mut Routing, usize) {
        (&mut self.routing, self.ui)
    }

    /// The owner of the effect rows.
    pub fn effects(&self) -> &Effects {
        &self.effects
    }

    /// The UI-loop pass over the values of the knobs and the send amounts: the DSP rows that are free to take a value are asked once, and both owners work from that set.
    ///
    /// # Safety
    /// The UI task runs it.
    pub(crate) unsafe fn tick_values<C: CoreApi>(&mut self, core: &C) {
        let live = self.dsp.live_rows(core);
        self.knobs.tick(core, &self.effects, live);
        self.sends.tick(core, &self.effects, live);
    }

    /// The knobs.
    pub fn knobs(&self) -> &Knobs {
        &self.knobs
    }

    /// The send cells.
    pub fn sends(&self) -> &Sends {
        &self.sends
    }

    /// The words published to the DSP.
    pub fn dsp(&self) -> &DspRows {
        &self.dsp
    }
}

impl Default for Fx {
    fn default() -> Fx {
        Fx::new()
    }
}

mod provider;
#[cfg(test)]
mod tests;
