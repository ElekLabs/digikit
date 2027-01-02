//! The question to the planner: which route an effect gets. The rule is `dkdevice_model::chain::Planner::route`; this file turns the effect, the saved route and what is taken into its
//! question. An effect whose route cannot be given gets a refusal, never another route.
use crate::effects::{Effect, ModuleId, Routes};
use dkdevice_model::chain::{Planner, Reach, Refusal, Route, Slots, Used, Wish};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_FX;
use dkrt_abi::settings_owner::Owner;
use dkrt_abi::settings_scope::Scope;
use dkrt_sdk::proto::E_SET_NO_PROJECT;

/// The device: master always; the send bus when the image has a send page, whatever its cells (`Some(cells)`: with 0 cells the bus is full, not absent); the pool is the effect rows.
pub(crate) fn reach(cells: Option<u32>) -> Reach {
    let send = if cells.is_some() {
        Route::Send.bit()
    } else {
        0
    };
    Reach::new(
        Route::Master.bit() | send,
        Slots::new(MAX_FX as u8, cells.unwrap_or(0).min(MAX_FX as u32) as u8),
    )
}

/// The route of an effect that allows `routes`, whose setting is `saved`, on an image whose send page has `cells` cells (`None`: no send page), with `sends` send cells in use. The row of the effect is the loader's: only the cells are counted.
pub(crate) fn pick(
    routes: Routes,
    saved: Option<Route>,
    cells: Option<u32>,
    sends: u32,
) -> Result<Route, Refusal> {
    let wish = Wish::new(0, routes.allow, routes.dflt).with_saved(saved);
    Planner::route(&reach(cells), &wish, &Used::counted(0, [0, sends as u8, 0]))
}

/// The route in the settings, `fx/route/<id>`: the open project's, else the device's; none when neither holds a route.
pub(crate) unsafe fn setting<C: CoreApi>(core: &C, id: &ModuleId) -> Option<Route> {
    let mut key = [0u8; crate::image::send_layout::KEY_MAX];
    let kn = id.key(b"route/", &mut key);
    let mut v = [0u8; 4];
    if core.settings_get(&Owner::FX, &key[..kn], &mut v).holds(1) {
        Route::from_wire(v[0])
    } else {
        None
    }
}

/// Save `route` for the effect of module `id` in the open project; with no project to hold it (never saved, or no project service) on the device. Was it saved? UI task.
pub(crate) unsafe fn save<C: CoreApi>(core: &C, id: &ModuleId, route: Route) -> bool {
    let mut key = [0u8; crate::image::send_layout::KEY_MAX];
    let kn = id.key(b"route/", &mut key);
    let put = |scope| core.settings_put(scope, &Owner::FX, &key[..kn], &[route.wire()]);
    let project = put(Scope::Project);
    if project.status() == E_SET_NO_PROJECT {
        put(Scope::Device).is_ok()
    } else {
        project.is_ok()
    }
}

/// The route `effect` has in the settings: the stored one when the effect allows it, else its default. It asks with no limit of cells, since the list shows what was chosen.
pub(crate) unsafe fn saved_route<C: CoreApi>(core: &C, effect: &Effect) -> Route {
    pick(
        effect.routes(),
        setting(core, effect.id()),
        Some(MAX_FX as u32),
        0,
    )
    .unwrap_or(Route::Master)
}

/// The routes an effect may be given now, as bits, when `pending_sends` (one bit each row) hold a send and the image has `cells` send cells: the row's own send is not counted.
pub(crate) fn offered(routes: Routes, row: usize, pending_sends: u32, cells: u32) -> u8 {
    let sends = (pending_sends & !(1 << row)).count_ones();
    let mut mask = 0;
    for r in [Route::Master, Route::Send] {
        let one = Routes {
            allow: routes.allow & r.bit(),
            dflt: r,
        };
        if pick(one, None, Some(cells), sends).is_ok() {
            mask |= r.bit();
        }
    }
    mask
}

#[cfg(test)]
mod tests;
