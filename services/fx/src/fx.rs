//! The owner object of the `fx` service. It owns the parts: the rows of the effect chain (`Effects`: who holds each row, its route and the routes it may take; `DspRows`: the words
//! published to the DSP), the knobs (`Knobs`), the send cells (`Sends`), the page rows (`Pages`), the page lists of the views (`ViewPages`) and the route change in progress (`RouteChange`), with the collection of one
//! module's builder calls (`Builder`) and what the effect guard has logged (`FxGuard`). A part imports neither another part nor `Fx`: `Fx` is the one that knows the order of a load, an
//! unload and a tick. What something outside the service reads by symbol (the page table, the hooks' tables, `DKRT_FX_COUNTS`) is a static in `image/`, written by the part that owns it
//! (see README.md).
//! `Provider` (`start`, `detach`), `Ticker`, `Reentry` and `Describe` are here, in one block each; `fx/provider.rs` holds the parts.
use crate::declared::Builder;
use crate::dsp_guard::FxGuard;
use crate::dsp_rows::DspRows;
use crate::effects::Effects;
use crate::image::{self, RowTables};
use crate::knobs::Knobs;
use crate::page_plan::Placed;
use crate::pages::Pages;
use crate::project_part::{Absent, Notice, Notices, PartPass, ProjectLink};
use crate::route::Route;
use crate::route_change::RouteChange;
use crate::route_view::RouteView;
use crate::sends::Sends;
use crate::view_pages::{Firmware, ViewFacts, ViewPages};
use core::mem::MaybeUninit;
use core::ptr::addr_of_mut;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_FX;
use dkrt_abi::mem::iw;

/// The fx service: no row held, nothing collected, nothing logged. The file's cell holds the one instance (`Provider::start_in`).
pub struct Fx {
    effects: Effects,
    dsp: DspRows,
    sends: Sends,
    knobs: Knobs,
    pages: Pages,
    view_pages: ViewPages,
    builder: Builder,
    guard: FxGuard,
    route_change: RouteChange,
    route_view: RouteView,
    /// The pass over the project, for the knob values and the send amounts.
    part: PartPass,
    /// The project service and the layout of the kits: what the values of the effects are kept in (`Real` on the card; a host build starts with none).
    project: &'static dyn ProjectLink,
    /// core/ui's handle for the FX ROUTING popups (0: the image has no UI).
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
            addr_of_mut!((*at).route_view).write(RouteView::new());
            (*at).route_view.clear();
            addr_of_mut!((*at).view_pages).write(ViewPages::new(ViewFacts::of_port()));
            (*at).sends.bind(tables.sends);
            (*at).knobs.bind(tables.knobs);
            addr_of_mut!((*at).part).write(PartPass::new());
            addr_of_mut!((*at).ui).write(ui);
            addr_of_mut!((*at).project).write(Fx::initial_link());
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

    /// The route change in progress, and the UI handle the popups are shown with (0: none).
    pub fn route_change(&mut self) -> (&mut RouteChange, usize) {
        (&mut self.route_change, self.ui)
    }

    /// The owner of the effect rows.
    pub fn effects(&self) -> &Effects {
        &self.effects
    }

    /// The project service of this build: the card's on the ColdFire, none on a host.
    pub(crate) fn initial_link() -> &'static dyn ProjectLink {
        #[cfg(target_arch = "m68k")]
        {
            &crate::project_part::Real
        }
        #[cfg(not(target_arch = "m68k"))]
        {
            &Absent
        }
    }

    /// Use `project` for the values of the effects and register the part with it: the file's `init` does this once (the project service takes a registration only from `init`). A host
    /// test gives a fake of the project service and the kit layout. The status of a refusal is the project service's.
    pub fn use_project<C: CoreApi>(&mut self, core: &C, project: &'static dyn ProjectLink) -> i32 {
        self.project = project;
        self.part.register(core, project)
    }

    /// Show what the user is to be told about the values of the effects.
    pub(crate) fn show(&self, notices: Notices) {
        for notice in notices.iter() {
            let line = match notice {
                Notice::NotKept(name) => crate::route_menu::not_kept_line(&name),
                Notice::Ignored => crate::route_menu::part_ignored_line(),
                Notice::NotSaved => crate::route_menu::not_saved_line(),
                Notice::None => continue,
            };
            crate::route_menu::toast(self.ui, &line);
        }
    }

    /// The UI-loop pass over the values of the knobs and the send amounts: the DSP rows that are free to take a value are asked once, and both owners work from that set.
    ///
    /// # Safety
    /// The UI task runs it.
    pub(crate) unsafe fn tick_values<C: CoreApi>(&mut self, core: &C) {
        self.project_pass(core);
        let live = self.dsp.live_rows(core);
        self.knobs.tick(core, &self.effects, live);
        self.sends.tick(core, &self.effects, live);
    }

    /// The pass of the project: the reserve, then what the project service and the stock loader told since the last pass, worked off by the knob values and the send amounts.
    unsafe fn project_pass<C: CoreApi>(&mut self, core: &C) {
        if image::info(core).is_null() {
            return;
        }
        let placed = self.knobs.placed() + self.sends.placed();
        self.part.reserve(self.project, placed);
        let mut notices = Notices::none();
        if let Some(news) = self.part.take(core, self.project, &mut notices) {
            self.knobs
                .project(core, self.project, &news, &mut self.part, &mut notices);
            self.sends
                .project(core, self.project, &news, &mut self.part, &mut notices);
        }
        self.show(notices);
    }

    /// Use `facts` for the effect views: the file takes its port's, a host test those of a fake main screen.
    pub fn use_views(&mut self, facts: ViewFacts) {
        self.view_pages = ViewPages::new(facts);
    }

    /// Make the page lists of the effect views show the placed effects (`ViewPages::apply`).
    ///
    /// # Safety
    /// The UI task runs it.
    pub(crate) unsafe fn place_pages<C: CoreApi>(&mut self, core: &C) {
        let mut routes = [None; MAX_FX];
        for (k, route) in routes.iter_mut().enumerate() {
            *route = self.effects.effect(k).map(|e| e.route());
        }
        self.show_pages(core, routes);
    }

    /// Put the stock page lists back into the views.
    ///
    /// # Safety
    /// The UI task runs it.
    pub(crate) unsafe fn drop_pages<C: CoreApi>(&mut self, core: &C) {
        self.show_pages(core, [None; MAX_FX]);
    }

    unsafe fn show_pages<C: CoreApi>(&mut self, core: &C, routes: [Option<Route>; MAX_FX]) {
        let inf = image::info(core);
        if inf.is_null() {
            return;
        }
        let placed = Placed {
            first: iw(inf, image::w::FIRST),
            slots: iw(inf, image::w::PAGES),
            routes,
        };
        self.view_pages.apply(core, &mut Firmware, &placed);
    }

    /// The effect pages.
    pub fn pages(&self) -> &Pages {
        &self.pages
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

mod load;
mod provider;
#[cfg(test)]
mod tests;
