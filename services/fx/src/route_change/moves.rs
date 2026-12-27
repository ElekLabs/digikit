//! `Moves`: what a project's install asks of the routes: every loaded effect whose wanted route is another than the one it runs on moves once. No list is kept: the next move is
//! decided from the rows and the settings of that moment, so another project installed in between decides anew. An effect that leaves a send cell goes before one that wants a
//! cell, and one that has to wait for that cell is looked at again when an effect is torn down (`freed`). All-zero bytes are its start state (no project installed).
use crate::effects::{Effect, Effects, ModuleId};
use crate::route::Route;
use dkrt_abi::dsp::MAX_FX;

/// One move: the effect's module record + 1, its module id and the route it is wanted on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Move {
    pub(crate) owner: u8,
    pub(crate) id: ModuleId,
    pub(crate) route: Route,
}

/// What `Moves::next` finds: the move to make, only effects that wait for a cell another is to leave, or nothing to move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Next {
    Go(Move),
    Held,
    Nothing,
}

pub(crate) struct Moves {
    due: bool,
    /// An effect waits for a cell: due again at the next teardown.
    held: bool,
    /// The module records + 1 whose reload was queued since the install (0: a free place): each moves once, so a load that fails is not tried again and again.
    tried: [u8; MAX_FX],
}

impl Moves {
    pub(crate) const fn new() -> Moves {
        Moves {
            due: false,
            held: false,
            tried: [0; MAX_FX],
        }
    }

    /// Look at every effect again.
    pub(crate) fn due(&mut self) {
        self.due = true;
        self.held = false;
        self.tried = [0; MAX_FX];
    }

    pub(crate) fn is_due(&self) -> bool {
        self.due
    }

    /// Nothing is left to move.
    pub(crate) fn done(&mut self) {
        self.due = false;
    }

    /// What is left waits for a cell.
    pub(crate) fn hold(&mut self) {
        self.due = false;
        self.held = true;
    }

    /// An effect was torn down, so a cell may be free: what waits for one is looked at again. Safe to repeat.
    pub(crate) fn freed(&mut self) {
        if self.held {
            self.held = false;
            self.due = true;
        }
    }

    /// The reload of module record `owner` (+ 1) was queued. Safe to repeat.
    pub(crate) fn tried(&mut self, owner: u8) {
        if !self.tried.contains(&owner) {
            if let Some(free) = self.tried.iter_mut().find(|t| **t == 0) {
                *free = owner;
            }
        }
    }

    /// The effect that moves next, on a send page of `cells` cells (`None`: no send page, so nothing moves): the first that leaves a send cell, else the first that wants one.
    /// One that wants a cell waits while none is free and an effect that is to leave one could not; with no such effect it moves, and its load refuses it. `wanted` is the
    /// route the settings give an effect.
    pub(crate) fn next(
        &self,
        effects: &Effects,
        cells: Option<u32>,
        wanted: impl Fn(&Effect) -> Route,
    ) -> Next {
        let Some(cells) = cells else {
            return Next::Nothing;
        };
        let loaded = || effects.iter().filter_map(|(_, row)| row.effect());
        let (mut leaves, mut wants, mut leaving, mut used) = (None, None, false, 0);
        for e in loaded() {
            let route = wanted(e);
            let on_send = e.route() == Route::Send;
            used += u32::from(on_send);
            if route == e.route() {
                continue;
            }
            leaving |= on_send;
            let owner = e.module().byte();
            if self.tried.contains(&owner) {
                continue;
            }
            let next = Some(Move {
                owner,
                id: *e.id(),
                route,
            });
            if on_send {
                leaves = leaves.or(next);
            } else {
                wants = wants.or(next);
            }
        }
        match (leaves, wants) {
            (Some(next), _) => Next::Go(next),
            (None, Some(next)) if used < cells || !leaving => Next::Go(next),
            (None, Some(_)) => Next::Held,
            (None, None) => Next::Nothing,
        }
    }
}

#[cfg(test)]
mod tests;
