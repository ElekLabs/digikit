//! The owner object of the `fx` service. It holds the collection of one module's builder calls (`Builder`) and what the effect guard has logged (`FxGuard`); the effect pages, the
//! send cells and the effect rows are tables the service keeps by name (`image::DKRT_FXP*`, `sends::DKRT_FXS`, `rows::DKRT_FROWS`: see README.md for the reader of each).
//! `Provider` (`start`, `detach`), `Ticker`, `Reentry` and `Describe` are here, in one block each; `fx/provider.rs` holds the parts.
use crate::declared::Builder;
use crate::dsp_guard::FxGuard;
use crate::route_menu::Routing;

/// The fx service: nothing collected, nothing logged. The file's cell holds the one instance (`Provider::start_in`).
pub struct Fx {
    builder: Builder,
    guard: FxGuard,
    routing: Routing,
    /// The UI handle the FX ROUTING row was added with (0: the image has no UI, or the row was refused).
    ui: usize,
}

impl Fx {
    /// An owner with nothing collected and nothing logged, and no table bound (`start` binds it).
    pub const fn new() -> Fx {
        Fx {
            builder: Builder::new(),
            guard: FxGuard::new(),
            routing: Routing::new(),
            ui: 0,
        }
    }

    /// The collection of the module whose `init` is open: the builder calls of the service file reach it here.
    pub fn builder(&mut self) -> &mut Builder {
        &mut self.builder
    }

    /// What the FX ROUTING steps keep between two popups, and the UI handle they show them with (0: none).
    pub fn routing(&mut self) -> (&mut Routing, usize) {
        (&mut self.routing, self.ui)
    }

    /// What the guard's diagnostics have logged already.
    pub(crate) fn guard(&mut self) -> &mut FxGuard {
        &mut self.guard
    }
}

impl Default for Fx {
    fn default() -> Fx {
        Fx::new()
    }
}

mod provider;
