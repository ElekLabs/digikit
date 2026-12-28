//! The parameter rows an effect module's effects take: what `module:check` writes to `[uses]` as `fx.param_rows` and `fx.send_rows`.
//!
//! The service leases one row of `fx_param_rows` for each knob of an effect's page and one for its MIX, and one row of `send_param_rows` for an effect that may run on a send bus
//! (`pages::apply`, `sends::apply`). `RowWants::of` counts them from the collection, so the numbers are what the module declared, not a limit. The commit logs them (`MODULE_FX_ROWS`); the
//! packer writes them into the module's header as claims, and the ledger refuses a shortage before the load. The apply-time lease stays as the backstop.
use crate::declared::{Collection, ROUTE_SEND};

/// The rows one module's effects take, over all its effects.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RowWants {
    param_rows: u32,
    send_rows: u32,
}

impl RowWants {
    /// The rows of the effects of collection `b`.
    pub fn of(b: &Collection) -> RowWants {
        let mut w = RowWants::default();
        let mut f = 0;
        while f < b.nf {
            w.param_rows += b.knobs(f).count() as u32 + 1;
            if b.fxs[f].allowed & ROUTE_SEND != 0 {
                w.send_rows += 1;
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
