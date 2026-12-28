//! How far each package of the manager has come: its [`State`] and whether it is attached to its services.

use crate::state::State;
use crate::steps::{sort, Steps};
use crate::LifecycleError;
use crate::{PackageId, MAX_PACKAGES};

#[derive(Clone, Copy)]
struct Slot {
    package: PackageId,
    state: State,
    /// How far the package came up: what its way out has to undo.
    reached: State,
    /// Whether `attach` answered `Ok` for the package (and `detach` has not run since).
    attached: bool,
    /// Its rows never became idle: its memory is retained, not freed.
    stuck: bool,
    /// Its way out did not end within the pass limit: it needs a restart, and nothing waits for it.
    held: bool,
    /// The passes it has waited in this state.
    waited: u32,
    /// Why the attach failed (the package stays in `Attaching` until its take-down runs; no attach call is made for it any more).
    failed: Option<LifecycleError>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Which {
    Held,
    /// Leaving and not held.
    Leaving,
    /// In `Attaching`, with no failed attach.
    Attaching,
    AttachFailed,
    /// Held, or in `Attaching`.
    Open,
}

/// The progress of every package that is not absent: placed, being brought up or down, active or waiting for a restore.
pub(super) struct Progress {
    slots: [Option<Slot>; MAX_PACKAGES],
}

impl Progress {
    pub(super) const fn new() -> Progress {
        Progress {
            slots: [None; MAX_PACKAGES],
        }
    }

    #[inline(never)]
    fn slot(&self, p: PackageId) -> Option<&Slot> {
        for s in &self.slots {
            match s {
                Some(x) if x.package == p => return Some(x),
                _ => {}
            }
        }
        None
    }

    #[inline(never)]
    fn slot_mut(&mut self, p: PackageId) -> Option<&mut Slot> {
        for s in &mut self.slots {
            match s {
                Some(x) if x.package == p => return Some(x),
                _ => {}
            }
        }
        None
    }

    /// The packages of one [`Which`], ascending by id: the one scan every list and every "any" comes from.
    #[inline(never)]
    fn select(&self, which: Which) -> Steps {
        let mut out = Steps::new();
        for s in &self.slots {
            let Some(s) = s else {
                continue;
            };
            let leaving = s.state >= State::Detaching;
            let attaching = s.state == State::Attaching;
            // an if chain, not a `match`: a dense match becomes a PC-relative jump table, which is not ColdFire code
            let keep = if which == Which::Held {
                s.held
            } else if which == Which::Leaving {
                leaving && !s.held
            } else if which == Which::Open {
                attaching || s.held
            } else {
                attaching && s.failed.is_some() == (which == Which::AttachFailed)
            };
            if keep {
                out.push(s.package);
            }
        }
        sort(&mut out);
        out
    }

    pub(super) fn state(&self, p: PackageId) -> Option<State> {
        self.slot(p).map(|s| s.state)
    }

    pub(super) fn attached(&self, p: PackageId) -> bool {
        self.slot(p).is_some_and(|s| s.attached)
    }

    /// Sets the state of `p` (a new package is not attached). A graph never holds more packages than slots.
    pub(super) fn set(&mut self, p: PackageId, state: State) {
        if let Some(s) = self.slot_mut(p) {
            if s.state != state {
                s.waited = 0;
            }
            s.state = state;
            if state <= State::Active {
                s.reached = state;
            }
        } else if let Some(free) = self.slots.iter_mut().find(|s| s.is_none()) {
            *free = Some(Slot {
                package: p,
                state,
                reached: state,
                attached: false,
                stuck: false,
                held: false,
                waited: 0,
                failed: None,
            });
        }
    }

    pub(super) fn set_attached(&mut self, p: PackageId, on: bool) {
        if let Some(s) = self.slot_mut(p) {
            s.attached = on;
        }
    }

    pub(super) fn remove(&mut self, p: PackageId) {
        if let Some(slot) = self
            .slots
            .iter_mut()
            .find(|s| matches!(s, Some(x) if x.package == p))
        {
            *slot = None;
        }
    }

    pub(super) fn reached(&self, p: PackageId) -> Option<State> {
        self.slot(p).map(|s| s.reached)
    }

    pub(super) fn stuck(&self, p: PackageId) -> bool {
        self.slot(p).is_some_and(|s| s.stuck)
    }

    pub(super) fn set_stuck(&mut self, p: PackageId) {
        if let Some(s) = self.slot_mut(p) {
            s.stuck = true;
        }
    }

    pub(super) fn held(&self, p: PackageId) -> bool {
        self.slot(p).is_some_and(|s| s.held)
    }

    pub(super) fn set_held(&mut self, p: PackageId) {
        if let Some(s) = self.slot_mut(p) {
            s.held = true;
        }
    }

    /// The held packages, ascending by id.
    pub(super) fn all_held(&self) -> Steps {
        self.select(Which::Held)
    }

    /// The packages that leave and are not held, ascending by id: one for each step that answered "not yet". Nothing waits for a held one.
    pub(super) fn leaving(&self) -> Steps {
        self.select(Which::Leaving)
    }

    /// The lowest-id package that leaves and waits for a step.
    pub(super) fn pending(&self) -> Option<PackageId> {
        self.leaving().as_slice().first().copied()
    }

    /// The packages in `Attaching`, ascending by id, a failed attach left out.
    pub(super) fn attaching(&self) -> Steps {
        self.select(Which::Attaching)
    }

    /// The packages whose attach failed and whose take-down has not run yet, ascending by id.
    pub(super) fn attach_failed(&self) -> Steps {
        self.select(Which::AttachFailed)
    }

    /// Whether `step` has something to do: a held package to ask again, or a package in `Attaching`.
    pub(super) fn any_open(&self) -> bool {
        !self.select(Which::Open).is_empty()
    }

    /// Records that the attach of `p` failed for `reason`: `attaching` leaves it out from now on.
    pub(super) fn set_attach_failed(&mut self, p: PackageId, reason: LifecycleError) {
        if let Some(s) = self.slot_mut(p) {
            s.failed = Some(reason);
        }
    }

    /// Why the attach of `p` failed, if it did.
    pub(super) fn attach_failure(&self, p: PackageId) -> Option<LifecycleError> {
        self.slot(p).and_then(|s| s.failed)
    }

    /// Counts one more pass of `p` waiting and gives the count; 0 for an absent package.
    pub(super) fn wait_one_more(&mut self, p: PackageId) -> u32 {
        self.slot_mut(p).map_or(0, |s| {
            s.waited = s.waited.saturating_add(1);
            s.waited
        })
    }
}
