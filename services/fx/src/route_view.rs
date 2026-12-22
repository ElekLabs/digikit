//! What another task may read of the routes: the describe words of the effect rows, published as one table.
use crate::effects::Effects;
use crate::placement::saved_route;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp;
use dkrt_abi::provider::WordSink;
use dkrt_abi::shared::Shared;

// `describe` gives one word for each effect row: the core refuses a section with more than `DESCRIBE_WORDS` words, so every row must fit
const _: () = assert!(dsp::MAX_FX <= dkrt_abi::DESCRIBE_WORDS);

/// What `describe` reads for each effect row: the module record + 1 that owns its page (0: none) and its word (the running route, the saved route, the allowed routes and the
/// default). It is published as one table (`publish`), so the MODULES handler's task, which may preempt the task that registers, removes or re-routes an effect, copies a
/// whole state in one masked section and never reads the owner, the route and the settings one after another.
struct View {
    owner: [u8; dsp::MAX_FX],
    word: [u32; dsp::MAX_FX],
}

static VIEW: Shared<View> = Shared::new(View {
    owner: [0; dsp::MAX_FX],
    word: [0; dsp::MAX_FX],
});

/// The owner of the published table: the one writer of `VIEW`. `describe` has no object (it runs on the MODULES handler's task, outside the owner), so the cell it reads is a static of this
/// file, as the cells of the machines and sequencer services are; the owner is the only code that writes it. The service empties it at its start (`clear`, as `TrackOwners::clear`).
pub struct RouteView(());

impl RouteView {
    /// The owner of the table. It does not touch the cell: `clear` empties it.
    pub fn new() -> RouteView {
        RouteView(())
    }

    /// Publish nothing: the service starts (or a host test begins) with no effect words. No task runs `describe` against the cell meanwhile.
    pub fn clear(&mut self) {
        // SAFETY: only the start of the service or a host test between runs calls it
        unsafe {
            VIEW.set_unmasked(View {
                owner: [0; dsp::MAX_FX],
                word: [0; dsp::MAX_FX],
            })
        };
    }

    /// Publish the describe words of every effect row: the state and the saved route are read outside a section (the settings are a call out), then copied in one (`VIEW`). Call it
    /// when a change of the page owners, the routes or the saved routes is complete. UI task.
    pub unsafe fn publish<C: CoreApi>(&mut self, core: &C, effects: &Effects) {
        let mut now = View {
            owner: [0; dsp::MAX_FX],
            word: [0; dsp::MAX_FX],
        };
        for (k, row) in effects.iter() {
            if let Some(e) = row.effect() {
                let running = e.route().bit();
                now.owner[k] = e.module().byte();
                now.word[k] = k as u32
                    | (running as u32) << 8
                    | (saved_route(core, e).bit() as u32) << 12
                    | (e.routes().allow as u32) << 16
                    | (e.routes().dflt.bit() as u32) << 20;
            }
        }
        VIEW.with(core, |v| {
            v.owner = now.owner;
            v.word = now.word;
        });
    }
}

/// The words of the MODULES reply for module record `owner` (1 ..): one for each effect row of the module that has a page, in row order (the `Describe` of the service). Bits 0 to 7
/// the row, then four bits each: the route it runs on, the route the settings give it now (differs from the running one after a pick that waits for its reload), the routes its
/// record allows and its default (`ROUTE_*`). It runs on the MODULES command handler's task, outside the owner: it copies the published table (`publish`) in one section.
pub fn describe<C: CoreApi>(core: &C, owner: u8, out: &mut WordSink) {
    if owner == 0 {
        return;
    }
    let (owners, words) = VIEW.with(core, |v| (v.owner, v.word));
    let mut k = 0;
    while k < dsp::MAX_FX {
        if owners[k] == owner {
            out.push(words[k]);
        }
        k += 1;
    }
}

impl Default for RouteView {
    fn default() -> RouteView {
        RouteView::new()
    }
}

#[cfg(test)]
mod tests;
