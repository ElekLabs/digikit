//! FX ROUTING: the list of the effects with a page, the popup of the routes one may take, and what a pick does (docs/findings/64-fx-send-page.md for the send routes).
//!
//! The logic runs over `CoreApi` and the small trait `Ui`; the service file implements `Ui` with the UI SDK (`dks/src/ui.rs`) and calls the three steps from its callbacks:
//!
//! - `list` (the DIGIKIT menu row): one row for each effect with a page, `NAME: SEND` or `NAME: MASTER`;
//! - `pick_effect` (a row of the list): the routes the effect may take now (`route_choice::choice`);
//! - `pick_route` (a route): on a change, save `fx/route/<module id>` first (in the open project, else on the device), then queue the reload of the effect's module; the reload registers the effect again and reads the key.
//!
//! A callback of the UI reaches the steps as an `Event` through the owner's `Reentry` queue (`RouteMenu::run`), so a pick that arrives while a call of the service runs is queued, never lost.
//!
//! `RouteMenu` keeps no state of its own: what the next step needs (the rows listed, the effect chosen) and the route change itself are in `RouteChange`, a field of the owner.
mod menu_text;
#[cfg(test)]
pub(crate) mod tests;
mod ui_bridge;
pub use menu_text::*;
#[cfg(not(target_arch = "m68k"))]
pub use ui_bridge::HOST_TOASTS;
pub(crate) use ui_bridge::{apply, attach, poll, toast};

/// What follows the effect's name when no route can be given to it.
const NO_ROUTE: &[u8] = b"NO ROUTE FREE";

use crate::effects::Effects;
use crate::route::Route;
use crate::route_change::{Done, Finished, Request, RouteChange, Tail};
use crate::route_choice::{self, Choice};
use crate::route_view::RouteView;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_FX;

/// The popup a step shows next: its `done` callback calls the matching step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Effect,
    Route,
}

/// What a UI callback asks of the steps; the owner's `Reentry` queue carries it to `RouteMenu::run`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The DIGIKIT menu row was opened.
    List,
    /// Row `n` of the effect list was chosen.
    Effect(u8),
    /// Route `n` of the route popup was chosen.
    Route(u8),
}

/// The UI the steps use (a choice popup and a toast). A `Line` is NUL terminated and cut to what the popup shows, so the adapter takes its bytes as they are.
pub trait Ui {
    /// Show a choice of `items`; `step` is the step its answer runs. False when it could not be shown.
    fn choice(&mut self, title: &Line, items: &[Line], step: Step) -> bool;
    fn toast(&mut self, text: &Line);
}

/// The popups of FX ROUTING. A unit: every step takes the `RouteChange` it works on.
pub struct RouteMenu;

impl RouteMenu {
    /// Run the step a UI callback asked for.
    pub fn run<C: CoreApi, U: Ui>(
        change: &mut RouteChange,
        core: &C,
        effects: &Effects,
        view: &mut RouteView,
        ui: &mut U,
        event: Event,
    ) {
        match event {
            Event::List => Self::list(change, core, effects, ui),
            Event::Effect(i) => Self::pick_effect(change, core, effects, ui, i as usize),
            Event::Route(i) => Self::pick_route(change, core, effects, view, ui, i as usize),
        }
    }

    /// The DIGIKIT menu row was opened: the list of the effects. A toast when no effect has a page.
    pub fn list<C: CoreApi, U: Ui>(
        change: &mut RouteChange,
        core: &C,
        effects: &Effects,
        ui: &mut U,
    ) {
        let mut lines = [Line::new(); MAX_FX];
        change.listed = 0;
        // SAFETY: the UI task runs the callbacks of the service
        let sends = unsafe { route_choice::saved_sends(core, effects) };
        for k in 0..MAX_FX {
            // SAFETY: as above
            let Some(effect) = (unsafe { route_choice::choice_in(core, effects, k, sends) }) else {
                continue;
            };
            lines[change.listed]
                .put_fit(name_of(effect.id()), LIST_NAME_MAX)
                .put(COLUMN)
                .put(b": ")
                .put(route_text(effect.saved));
            change.rows[change.listed] = (k as u8, effect.owner);
            change.listed += 1;
        }
        if change.listed == 0 {
            ui.toast(&Line::of("NO EFFECTS LOADED"));
            return;
        }
        if !ui.choice(
            &Line::of("FX ROUTING"),
            &lines[..change.listed],
            Step::Effect,
        ) {
            ui.toast(&Line::of(BUSY));
        }
    }

    /// Row `index` of the list was chosen: the routes the effect may take now.
    pub fn pick_effect<C: CoreApi, U: Ui>(
        change: &mut RouteChange,
        core: &C,
        effects: &Effects,
        ui: &mut U,
        index: usize,
    ) {
        let Some((k, effect)) = Self::chosen(change, core, effects, index) else {
            ui.toast(&Line::of("NO EFFECTS LOADED"));
            return;
        };
        change.row = k;
        change.row_owner = effect.owner;
        change.offered_len = 0;
        if effect.send_allowed {
            change.offered[change.offered_len] = Route::Send;
            change.offered_len += 1;
        }
        if effect.master_allowed {
            change.offered[change.offered_len] = Route::Master;
            change.offered_len += 1;
        }
        if change.offered_len == 0 {
            ui.toast(toast_start(effect.id()).put(NO_ROUTE));
            return;
        }
        let mut items = [Line::new(); 2];
        for (item, route) in items.iter_mut().zip(&change.offered[..change.offered_len]) {
            item.put(route_text(*route));
        }
        if !ui.choice(
            Line::new()
                .put_fit(name_of(effect.id()), TITLE_MAX - ROUTE_TITLE.len())
                .put(ROUTE_TITLE),
            &items[..change.offered_len],
            Step::Route,
        ) {
            ui.toast(&Line::of(BUSY));
        }
    }

    /// Route `index` of the second popup was chosen: `RouteChange::request` saves it and queues the reload; the toast of a queued reload comes from `poll`, when the job has ended.
    pub fn pick_route<C: CoreApi, U: Ui>(
        change: &mut RouteChange,
        core: &C,
        effects: &Effects,
        view: &mut RouteView,
        ui: &mut U,
        index: usize,
    ) {
        if index >= change.offered_len {
            return;
        }
        let route = change.offered[index];
        // SAFETY: the UI task runs the callbacks of the service
        let Some(effect) = (unsafe { route_choice::choice(core, effects, change.row) }) else {
            ui.toast(&Line::of("NO EFFECTS LOADED"));
            return;
        };
        if effect.owner != change.row_owner {
            // the module of the row was reloaded or replaced while the popup was open: the routes offered were for another effect
            ui.toast(&Line::of(BUSY));
            return;
        }
        let mut line = toast_start(effect.id());
        // an if chain: a match over all five outcomes compiles to a jump table in the code, which the ISA check of the object refuses
        let outcome = change.request(core, effects, view, &effect, route);
        if let Request::Says { route, tail } = outcome {
            line.put(route_text(route)).put(match tail {
                Tail::Applied => &[],
                Tail::Pending => PENDING,
                Tail::OnStop => ON_STOP,
            });
            ui.toast(&line);
        } else if outcome == Request::Busy {
            ui.toast(&Line::of(BUSY));
        } else if outcome != Request::Queued {
            ui.toast(line.put(if outcome == Request::NotSaved {
                b"NOT SAVED"
            } else {
                b"RESTART TO APPLY"
            }));
        }
    }

    /// Once per UI pass: the toast for the end of the reload that was queued.
    pub fn poll<C: CoreApi, U: Ui>(change: &mut RouteChange, core: &C, ui: &mut U) {
        if let Some(finished) = change.poll(core) {
            ui.toast(&Self::end_of(&finished));
        }
    }

    /// The toast for the end of a reload.
    fn end_of(finished: &Finished) -> Line {
        let mut line = toast_start(finished.id());
        match finished.done {
            Done::Applied(route) => {
                line.put(route_text(route));
            }
            Done::OnStop(route) => {
                line.put(route_text(route)).put(ON_STOP);
            }
            Done::NoRoute => {
                line.put(NO_ROUTE);
            }
            Done::Restart => {
                line.put(b"RESTART TO APPLY");
            }
        }
        line
    }

    /// The effect of list row `index`, when it still is the one that was listed.
    fn chosen<C: CoreApi>(
        change: &RouteChange,
        core: &C,
        effects: &Effects,
        index: usize,
    ) -> Option<(usize, Choice)> {
        let (k, owner) = *change.rows[..change.listed].get(index)?;
        // SAFETY: the UI task runs the callbacks of the service
        let effect = unsafe { route_choice::choice(core, effects, k as usize) }?;
        (effect.owner == owner).then_some((k as usize, effect))
    }
}
