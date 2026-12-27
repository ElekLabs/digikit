//! `RouteChange`: the one way an effect moves to another route, a reload of its module. It takes the route the user picked (`request`) and, after a project was installed, the
//! effects that run on another route than the settings now say (`installed`, then `advance`; `Moves` says which is next), one at a time. `RouteMenu` draws the popups and asks
//! it; the owner calls `poll` and `advance` once per UI pass and `effect_gone` from `detach`. All-zero bytes are its start state (nothing listed, nothing chosen, no reload
//! awaited, no project installed), so `Fx` makes it in place.
mod moves;
#[cfg(test)]
mod tests;
use crate::effects::{Effects, ModuleId};
use crate::image::page_cells;
use crate::placement::{save, saved_route};
use crate::route::Route;
use crate::route_choice::Choice;
use crate::route_view::RouteView;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_FX;
use dkrt_sdk::{E_BUSY, E_PLAN_FIT, E_RELOAD_PLAYING, LIVE_RELOAD, OK};
use moves::{Move, Moves, Next};

/// What a request of a route change comes to; the menu shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    /// The route could not be saved; nothing was queued.
    NotSaved,
    /// The runtime has a job running: nothing is saved and the same pick can be made again.
    Busy,
    /// The route is saved but the runtime would not queue the reload: it applies at the next boot.
    Restart,
    /// The route is saved and the reload is queued: the end of the job says more (`RouteChange::poll`).
    Queued,
    /// Nothing is queued by this request: the route that applies (or is awaited) is `route`, followed by `tail`.
    Says { route: Route, tail: Tail },
}

/// What follows the route in a toast.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tail {
    /// The route is the one in force.
    Applied,
    /// The reload is queued or running.
    Pending,
    /// The reload waits for the transport to stop.
    OnStop,
}

/// The end of the reload a pick queued, for the toast: the effect's module id and what came of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finished {
    id: ModuleId,
    pub done: Done,
}

impl Finished {
    /// The module id of the effect.
    pub fn id(&self) -> &[u8] {
        self.id.as_bytes()
    }
}

/// How a queued reload ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Done {
    /// The reload ran: the route applies.
    Applied(Route),
    /// The transport plays: the runtime reloads the module at stop.
    OnStop(Route),
    /// The load refused the effect: no cell is free for its route.
    NoRoute,
    /// The job failed some other way: the route applies at the next boot.
    Restart,
}

/// The pick whose reload the service waits for: the job it queued (by serial), or, once that job refused for the transport, the reload the runtime does at stop.
#[derive(Clone, Copy)]
struct Waiting {
    id: ModuleId,
    /// The module record + 1 the effect had when the pick was made.
    owner: u8,
    route: Route,
    /// The serial of the live job the pick queued (`DkrtLive::serial`).
    serial: u32,
    /// The job was refused for the playing transport: the runtime reloads the module at stop.
    deferred: bool,
}

impl Waiting {
    fn id(&self) -> &[u8] {
        self.id.as_bytes()
    }
}

/// The reload awaited: a tag first, so all-zero bytes are `Idle`.
#[repr(u8)]
#[derive(Clone, Copy)]
enum Wait {
    Idle = 0,
    For(Waiting),
}

/// The route change in progress.
pub struct RouteChange {
    /// The effect rows of the list the menu showed, with the owner each had when it was shown.
    pub(crate) rows: [(u8, u8); MAX_FX],
    pub(crate) listed: usize,
    /// The effect row the second popup is for, and the routes it offers (send first).
    pub(crate) row: usize,
    /// The module record + 1 the effect row had when its routes were offered: a pick for a row of another owner is stale.
    pub(crate) row_owner: u8,
    pub(crate) offered: [Route; 2],
    pub(crate) offered_len: usize,
    /// The reload of the last pick is queued: the module id, its route and whether the toast of its end is due.
    wait: Wait,
    /// The moves a project's install asked for.
    moves: Moves,
}

impl RouteChange {
    /// A route change with nothing listed, nothing chosen and no reload awaited.
    pub const fn new() -> RouteChange {
        RouteChange {
            rows: [(0, 0); MAX_FX],
            listed: 0,
            row: 0,
            row_owner: 0,
            offered: [Route::Send; 2],
            offered_len: 0,
            wait: Wait::Idle,
            moves: Moves::new(),
        }
    }

    fn waiting(&self) -> Option<Waiting> {
        match self.wait {
            Wait::Idle => None,
            Wait::For(w) => Some(w),
        }
    }

    /// Save `route` as the setting of this change's effect row (`placement::save`) and publish the route view with it: was it saved? A row with no loaded effect has no
    /// module id: nothing is saved. UI task.
    pub(crate) unsafe fn save_route<C: CoreApi>(
        &self,
        core: &C,
        effects: &Effects,
        view: &mut RouteView,
        route: Route,
    ) -> bool {
        let Some(e) = effects.effect(self.row) else {
            return false;
        };
        let saved = save(core, e.id(), route);
        view.publish(core, effects);
        saved
    }

    /// Change the route of the effect `effect` (row `self.row`, `effect` as `route_choice::choice` gave it) to `route`. A changed route is saved first (a failed save queues
    /// nothing), then the effect moves (`start`); while a live job runs nothing is saved. While a reload is deferred to the stop, a re-pick never starts a second job:
    /// `reload_when_possible` is ignored while the module is queued and marks it again when the queue gave up.
    pub fn request<C: CoreApi>(
        &mut self,
        core: &C,
        effects: &Effects,
        view: &mut RouteView,
        effect: &Choice,
        route: Route,
    ) -> Request {
        let waiting = self
            .waiting()
            .filter(|w| w.owner == effect.owner && w.id() == effect.id());
        if let Some(w) = waiting.filter(|w| w.deferred) {
            if route != effect.saved {
                // SAFETY: the UI task runs the callbacks of the service
                if unsafe { !self.save_route(core, effects, view, route) } {
                    return Request::NotSaved;
                }
            }
            self.wait = Wait::For(Waiting { route, ..w });
            // SAFETY: as above
            unsafe { core.reload_when_possible(effect.id()) };
            return Request::Says {
                route,
                tail: Tail::OnStop,
            };
        }
        if route != effect.saved {
            // SAFETY: as above
            if unsafe { core.live_state() }.phase == 1 {
                return Request::Busy;
            }
            // SAFETY: as above
            if unsafe { !self.save_route(core, effects, view, route) } {
                return Request::NotSaved;
            }
            return self.start(core, effect.owner, effect.id, route);
        }
        // the saved route is not the applied one while its reload waits
        let tail = match waiting {
            Some(w) if w.deferred => Tail::OnStop,
            Some(_) => Tail::Pending,
            None if effects.effect(self.row).is_some_and(|e| e.route() != route) => {
                // the effect has yet to move, or its move failed: try again
                self.moves.due();
                Tail::Pending
            }
            None => Tail::Applied,
        };
        Request::Says {
            route: waiting.map_or(route, |w| w.route),
            tail,
        }
    }

    /// Move the effect of module record `owner` (+ 1) to `route`, which the settings hold: queue the reload of its module; the job runs later from the UI loop and the load reads
    /// the setting. The job may still refuse (the transport plays, a menu is open): its end decides the toast (`poll`).
    fn start<C: CoreApi>(&mut self, core: &C, owner: u8, id: ModuleId, route: Route) -> Request {
        // SAFETY: the UI task; the path is NUL terminated and lives in the runtime's module table
        let queued = unsafe { core.live(LIVE_RELOAD, core.module_path(owner)) };
        if queued == E_BUSY {
            return Request::Busy;
        }
        self.moves.tried(owner);
        if queued != OK {
            return Request::Restart;
        }
        // SAFETY: as above; the job just queued is the one the state describes
        let serial = unsafe { core.live_state() }.serial;
        self.wait = Wait::For(Waiting {
            id,
            owner,
            route,
            serial,
            deferred: false,
        });
        Request::Queued
    }

    /// A project's data was installed: the settings may give the loaded effects other routes, so they are decided anew. A reload that waits for the stop was the earlier
    /// project's to wait for (the runtime still does it, and its load reads the setting of that moment).
    pub(crate) fn installed(&mut self) {
        if self.waiting().is_some_and(|w| w.deferred) {
            self.wait = Wait::Idle;
        }
        self.moves.due();
    }

    /// Once per UI pass, after `poll`: the next effect that a project's install asked to move, when no live job runs and no job of an earlier move is still to end. A reload that
    /// waits for the stop holds nothing back: it is the runtime's, which may drop it without a word. A route that cannot be given is moved all the same, and the load refuses it
    /// as it refuses it at a boot. `Some` when the runtime would not queue the move: its end, for the toast.
    pub(crate) fn advance<C: CoreApi>(&mut self, core: &C, effects: &Effects) -> Option<Finished> {
        // SAFETY: the UI task runs the tick
        if !self.moves.is_due()
            || self.waiting().is_some_and(|w| !w.deferred)
            || unsafe { core.live_state() }.phase == 1
        {
            return None;
        }
        // SAFETY: as above
        let cells = unsafe { page_cells(core) };
        let next = self.moves.next(effects, cells, |e| {
            // SAFETY: as above
            unsafe { saved_route(core, e) }
        });
        match next {
            Next::Go(Move { owner, id, route }) => {
                let refused = self.start(core, owner, id, route) == Request::Restart;
                refused.then_some(Finished {
                    id,
                    done: Done::Restart,
                })
            }
            Next::Held => {
                self.moves.hold();
                None
            }
            Next::Nothing => {
                self.moves.done();
                None
            }
        }
    }

    /// Once per UI pass: the end of the reload that was queued, found by the job's serial (the live state holds the last job only: a job that started after ours leaves our end in
    /// `done_*`). Success applies the route; a transport that plays defers the reload to its stop (`reload_when_possible`: the runtime retries until then); any other refusal leaves the
    /// saved route for the next boot. `None` while the job runs, when nothing is awaited and when the job's end is gone (the state moved on by more than one job).
    pub fn poll<C: CoreApi>(&mut self, core: &C) -> Option<Finished> {
        let w = self.waiting()?;
        if w.deferred {
            return None;
        }
        // SAFETY: the UI task runs the tick
        let job = unsafe { core.live_state() };
        let result = if job.serial == w.serial {
            if job.phase != 2 {
                return None;
            }
            job.result
        } else if job.done_serial == w.serial {
            job.done_result
        } else {
            self.wait = Wait::Idle;
            return None;
        };
        let done = if result == OK {
            self.wait = Wait::Idle;
            Done::Applied(w.route)
        } else if result == E_RELOAD_PLAYING {
            // SAFETY: as above
            unsafe { core.reload_when_possible(w.id()) };
            self.wait = Wait::For(Waiting {
                deferred: true,
                ..w
            });
            Done::OnStop(w.route)
        } else {
            self.wait = Wait::Idle;
            if result == E_PLAN_FIT {
                Done::NoRoute
            } else {
                Done::Restart
            }
        };
        Some(Finished { id: w.id, done })
    }

    /// The effect of module record `owner` (+ 1) is torn down (`Provider::detach`). The teardown of the reload this service queued is not its end: the job is running and the wait
    /// stays. Any other teardown (an unload, another reload, the deferred reload at stop) answers the wait: nothing is due. Safe to repeat.
    pub fn effect_gone<C: CoreApi>(&mut self, core: &C, owner: u8) {
        self.moves.freed();
        let Some(w) = self.waiting() else { return };
        if w.owner != owner {
            return;
        }
        // SAFETY: the UI task runs `detach`
        let job = unsafe { core.live_state() };
        if !w.deferred && job.phase == 1 && job.serial == w.serial {
            return;
        }
        self.wait = Wait::Idle;
    }
}

impl Default for RouteChange {
    fn default() -> RouteChange {
        RouteChange::new()
    }
}
