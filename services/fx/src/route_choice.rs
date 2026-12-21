//! What the FX ROUTING list asks of an effect row: its module, saved route and the routes it may be given now, and the write of a new route.
use crate::effects::Effects;
use crate::image::slots;
use crate::placement::{offered, saved_route};
use crate::route::Route;
use dkrt_abi::core_api::CoreApi;

/// An effect row that has a page, as the list offers it: its module record + 1, its module id, the route in the settings and the routes it may be given now.
pub struct Choice {
    pub owner: u8,
    pub id: [u8; 32],
    pub id_len: usize,
    pub saved: Route,
    pub send_allowed: bool,
    pub master_allowed: bool,
}

impl Choice {
    /// The module id.
    pub fn id(&self) -> &[u8] {
        &self.id[..self.id_len]
    }
}

/// The rows whose saved route is SEND, as bits (the rows that have a page). UI task.
pub unsafe fn saved_sends<C: CoreApi>(core: &C, effects: &Effects) -> u32 {
    let mut sends = 0u32;
    for (j, row) in effects.iter() {
        if let Some(e) = row.effect() {
            if saved_route(core, e) == Route::Send {
                sends |= 1 << j;
            }
        }
    }
    sends
}

/// Effect row `k`, or `None` when it has no page. The routes allowed are the effect's own (`allowed_choices`): SEND is absent when every send cell is taken by another effect
/// (the saved sends of the other rows count, the row's own does not). UI task.
pub unsafe fn choice<C: CoreApi>(core: &C, effects: &Effects, k: usize) -> Option<Choice> {
    choice_in(core, effects, k, saved_sends(core, effects))
}

/// `choice` with the saved sends read once (`saved_sends`): a list of all rows reads each setting once.
pub unsafe fn choice_in<C: CoreApi>(
    core: &C,
    effects: &Effects,
    k: usize,
    saved_sends: u32,
) -> Option<Choice> {
    let e = effects.effect(k)?;
    let allowed = offered(e.routes(), k, saved_sends, slots(core));
    let mut id = [0u8; 32];
    id.copy_from_slice(e.id().padded());
    Some(Choice {
        owner: e.module().byte(),
        id,
        id_len: e.id().as_bytes().len(),
        saved: if saved_sends & (1 << k) != 0 {
            Route::Send
        } else {
            Route::Master
        },
        send_allowed: Route::Send.in_mask(allowed),
        master_allowed: Route::Master.in_mask(allowed),
    })
}
