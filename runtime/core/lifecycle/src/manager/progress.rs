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

    fn find(&self, p: PackageId) -> Option<usize> {
        self.slots
            .iter()
            .position(|s| matches!(s, Some(x) if x.package == p))
    }

    pub(super) fn state(&self, p: PackageId) -> Option<State> {
        self.find(p).and_then(|i| self.slots[i]).map(|s| s.state)
    }

    pub(super) fn attached(&self, p: PackageId) -> bool {
        self.find(p)
            .and_then(|i| self.slots[i])
            .is_some_and(|s| s.attached)
    }

    /// Sets the state of `p` (a new package is not attached). A graph never holds more packages than slots.
    pub(super) fn set(&mut self, p: PackageId, state: State) {
        match self.find(p) {
            Some(i) => {
                let s = self.slots[i].as_mut().unwrap();
                if s.state != state {
                    s.waited = 0;
                }
                s.state = state;
                if state <= State::Active {
                    s.reached = state;
                }
            }
            None => {
                if let Some(free) = self.slots.iter().position(|s| s.is_none()) {
                    self.slots[free] = Some(Slot {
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
        }
    }

    pub(super) fn set_attached(&mut self, p: PackageId, on: bool) {
        if let Some(i) = self.find(p) {
            self.slots[i].as_mut().unwrap().attached = on;
        }
    }

    pub(super) fn remove(&mut self, p: PackageId) {
        if let Some(i) = self.find(p) {
            self.slots[i] = None;
        }
    }

    fn get(&self, p: PackageId) -> Option<Slot> {
        self.find(p).and_then(|i| self.slots[i])
    }

    fn slot_mut(&mut self, p: PackageId) -> Option<&mut Slot> {
        match self.find(p) {
            Some(i) => self.slots[i].as_mut(),
            None => None,
        }
    }

    pub(super) fn reached(&self, p: PackageId) -> Option<State> {
        self.get(p).map(|s| s.reached)
    }

    pub(super) fn stuck(&self, p: PackageId) -> bool {
        self.get(p).is_some_and(|s| s.stuck)
    }

    pub(super) fn set_stuck(&mut self, p: PackageId) {
        if let Some(s) = self.slot_mut(p) {
            s.stuck = true;
        }
    }

    pub(super) fn held(&self, p: PackageId) -> bool {
        self.get(p).is_some_and(|s| s.held)
    }

    pub(super) fn set_held(&mut self, p: PackageId) {
        if let Some(s) = self.slot_mut(p) {
            s.held = true;
        }
    }

    pub(super) fn any_held(&self) -> bool {
        self.slots.iter().flatten().any(|s| s.held)
    }

    /// The held packages, ascending by id.
    pub(super) fn all_held(&self) -> Steps {
        let mut out = Steps::new();
        for s in self.slots.iter().flatten().filter(|s| s.held) {
            out.push(s.package);
        }
        sort(&mut out);
        out
    }

    /// The packages that leave and are not held, ascending by id: one for each step that answered "not yet".
    pub(super) fn leaving(&self) -> Steps {
        let mut out = Steps::new();
        for s in self
            .slots
            .iter()
            .flatten()
            .filter(|s| s.state >= State::Detaching && !s.held)
        {
            out.push(s.package);
        }
        sort(&mut out);
        out
    }

    /// The lowest-id package that leaves and waits for a step (a held one does not count: nothing waits for it).
    pub(super) fn pending(&self) -> Option<PackageId> {
        self.slots
            .iter()
            .flatten()
            .filter(|s| s.state >= State::Detaching && !s.held)
            .map(|s| s.package)
            .min()
    }

    /// Whether a package is in `Attaching`, a failed attach included.
    pub(super) fn any_attaching(&self) -> bool {
        self.slots
            .iter()
            .flatten()
            .any(|s| s.state == State::Attaching)
    }

    /// The packages in `Attaching`, ascending by id.
    pub(super) fn attaching(&self) -> Steps {
        let mut out = Steps::new();
        for s in self
            .slots
            .iter()
            .flatten()
            .filter(|s| s.state == State::Attaching && s.failed.is_none())
        {
            out.push(s.package);
        }
        sort(&mut out);
        out
    }

    /// Records that the attach of `p` failed for `reason`: `attaching` leaves it out from now on.
    pub(super) fn set_attach_failed(&mut self, p: PackageId, reason: LifecycleError) {
        if let Some(i) = self.find(p) {
            self.slots[i].as_mut().unwrap().failed = Some(reason);
        }
    }

    /// The packages whose attach failed and whose take-down has not run yet, ascending by id.
    pub(super) fn attach_failed(&self) -> Steps {
        let mut out = Steps::new();
        for s in self
            .slots
            .iter()
            .flatten()
            .filter(|s| s.state == State::Attaching && s.failed.is_some())
        {
            out.push(s.package);
        }
        sort(&mut out);
        out
    }

    /// Why the attach of `p` failed, if it did.
    pub(super) fn attach_failure(&self, p: PackageId) -> Option<LifecycleError> {
        self.find(p)
            .and_then(|i| self.slots[i])
            .and_then(|s| s.failed)
    }

    /// Counts one more pass of `p` waiting for its attach and gives the count; 0 for an absent package.
    pub(super) fn wait_one_more(&mut self, p: PackageId) -> u32 {
        match self.find(p) {
            Some(i) => {
                let s = self.slots[i].as_mut().unwrap();
                s.waited = s.waited.saturating_add(1);
                s.waited
            }
            None => 0,
        }
    }
}
