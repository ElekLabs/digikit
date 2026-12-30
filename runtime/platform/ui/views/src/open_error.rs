//! Why the pool did not open a view: the status that core/ui logs for the module (`UI_OPEN_REFUSED`).

use dkrt_sdk::{E_BUSY, E_CONTEXT, E_CONTRACT, E_NOMEM};

/// A refused open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenError {
    /// The desc is wrong: none, a `size` this runtime does not know, no `id` or no `draw`, an unknown flag, a `tick` with no period.
    Desc,
    /// A view cannot be opened now: a synthetic up is being delivered.
    Context,
    /// All the slots are taken.
    Busy,
    /// The per-pass poll could not start (the code it gave).
    Poll(i32),
    /// The firmware could not make the view.
    Push,
}

impl OpenError {
    /// The status of `<dk/core/status.h>`. A chain of tests: a `match` over five arms becomes a jump table, which is not ColdFire code that patchkit accepts.
    pub const fn status(self) -> i32 {
        if let Self::Poll(code) = self {
            return code;
        }
        if matches!(self, Self::Desc) {
            return E_CONTRACT;
        }
        if matches!(self, Self::Context) {
            return E_CONTEXT;
        }
        if matches!(self, Self::Busy) {
            return E_BUSY;
        }
        E_NOMEM
    }
}
