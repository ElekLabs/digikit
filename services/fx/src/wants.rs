//! The parameter rows an effect module's builder calls take: what `module:check` writes to `[uses]` as `fx.param_rows` and `fx.send_rows`.
//!
//! The service leases one row of `fx_param_rows` for each knob of an effect's page and one for its MIX, and one row of `send_param_rows` for an effect that may run on a send bus
//! (`fxpage::apply`, `fxsend::apply`). `RowWants::of` counts them from the collection, so the numbers are what `init` declared, not a limit. The commit logs them (`MODULE_FX_ROWS`); the
//! packer writes them into the module's header as claims, and the ledger refuses a shortage before the load. The apply-time lease stays as the backstop.
use crate::builder::{Build, ROUTE_SEND};

/// The rows one module's effects take, over all its effects.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RowWants {
    param_rows: u32,
    send_rows: u32,
}

impl RowWants {
    /// The rows of the effects of collection `b`. An effect with no page takes none: it has no knobs, no MIX row and no send knob.
    pub fn of(b: &Build) -> RowWants {
        let mut w = RowWants::default();
        let mut f = 0;
        while f < b.nf {
            let fx = &b.fxs[f];
            if fx.page >= 0 {
                let mut knobs = 0;
                let mut i = 0;
                while i < b.nparam {
                    if b.params[i].page as i32 == fx.page {
                        knobs += 1;
                    }
                    i += 1;
                }
                w.param_rows += knobs + 1;
                if fx.routes_set && fx.allowed & ROUTE_SEND != 0 {
                    w.send_rows += 1;
                }
            }
            f += 1;
        }
        w
    }

    /// Rows of the platform table `fx_param_rows`: the knobs of every page and one MIX row each.
    pub fn param_rows(&self) -> u32 {
        self.param_rows
    }

    /// Rows of the platform table `send_param_rows`: one for each effect that may run on a send bus.
    pub fn send_rows(&self) -> u32 {
        self.send_rows
    }

    /// Nothing is taken.
    pub fn is_none(&self) -> bool {
        self.param_rows == 0 && self.send_rows == 0
    }
}
