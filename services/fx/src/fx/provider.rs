//! The parts of the service contract the owner `Fx` has: `Provider`, `Ticker`, `Reentry` and `Describe`, the `Records` part (the effect records of the `register` section) and the `DspPart`.
use super::Fx;
use crate::declared::CollectionSize;
use crate::effects::ModuleOwner;
use crate::records::validate;
use crate::route_menu;
use crate::{dsp_guard, dsp_rows, image, route_view};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_FX;
use dkrt_abi::dsp::{DspSec, Job};
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::provider::{
    Consumer, ConsumerId, Describe, Provider, Reentry, Status, Ticker, WordSink,
};
use dkrt_abi::provider::{DspPart, Records};
use dkrt_abi::record_mask::RecordMask;
use dkrt_abi::service::{check_step, CheckCtx, ModuleCommitCtx, Problem};
use dkrt_abi::service::{tick_phase, Claim, RowWrite, TableFault};
use dkrt_sdk::fault::DIAG_WORDS;
use dkrt_sdk::*;

impl<C: CoreApi> Provider<C> for Fx {
    /// The file's `init`, before its hooks are installed: the table of the effect pages is bound (the device facts and the parameter blocks of `rows_info`), or the file is refused (`E_NO_REGISTRY`: no `rows_info` with the blocks, or no effect pages on this device).
    fn start_in(core: &C, slot: &mut core::mem::MaybeUninit<Fx>) -> Result<(), Status> {
        // the platform tables are opened first: a refusal here has changed nothing, and the bind below is the last step that can fail
        // SAFETY: inside `start_in`, where the core issues the table handles
        let tables = unsafe { image::open_rows(core) }?;
        // a second start (a reload of the file) keeps the live table (`bind` does not make it again over it)
        // SAFETY: the table is this crate's static;
        let r = unsafe { image::PageTable.bind(core) };
        if r != dkrt_sdk::OK {
            return Err(r);
        }
        // the project service takes the registration of the part from `init` only; a refusal refuses the start, so no effect is placed whose values nothing keeps
        let status = crate::project_part::register(core, Fx::initial_link());
        if status != OK {
            return Err(status);
        }
        Fx::make_in(slot, route_menu::attach(), tables);
        // SAFETY: `make_in` wrote every field
        let fx = unsafe { slot.assume_init_mut() };
        // the click of an effect knob: the encoder ids of this device (`click_ids`; 0: the device has none, so no click)
        fx.clicks.bind_device(core);
        fx.part.note_registered();
        Ok(())
    }

    /// The file goes (a reload of fx, or of the project service, which takes fx down first): the knob values and send amounts of every row and cell go into the project's part, or the next start would install the
    /// part's older bytes over them. The effect modules are down by then: their rows hold their values parked.
    fn stop(&mut self, core: &C) {
        // No view lists an effect page here, and none did while the loader put the sites of fx back (also over several passes, when a restore answers busy): the loader
        // takes every effect module down before fx, and its `detach` takes the page out of the views first. `drop_pages` repeats that and writes nothing then. A start
        // that fails after its hooks went in has placed no effect, so it changed no view.
        // SAFETY: the UI task runs `stop`
        unsafe {
            self.drop_pages(core);
            self.save_values(core);
        }
    }

    /// Never: it holds the effect values of the kits until they are kept with the project, and a value turned and not saved must still be there when a module loads again.
    fn can_leave(&self, _core: &C) -> bool {
        false
    }

    // An effect module is torn down like any other (`can_stop` keeps its default): the loader's `DspPart::clear` (the row's pc to "free" first, so the chain skips it at once: the
    // master chain passes the signal dry, a send bus returns nothing) and `detach` (page row, views, send cell, defaults) are the teardown, whatever route the effect runs on. The route
    // is a setting keyed by the module id, so the next load of the module gets it back; the knob values and the send amounts stay in the kits (`Kept`).
    fn detach(&mut self, core: &C, consumer: ConsumerId) {
        self.open_collection.end();
        // no callback of the module that goes may run, and its click flow ends
        self.clicks.forget_owner(consumer.get());
        // the wait of a reload that tore this effect down some other way is over
        self.route_change.effect_gone(core, consumer.get());
        if let Some(module) = ModuleOwner::of_byte(consumer.get()) {
            // SAFETY: the UI task runs `detach`; `consumer` is a module record + 1
            unsafe { self.unload_module(core, module) };
        }
    }
}

impl<C: CoreApi> Ticker<C> for Fx {
    fn tick(&mut self, core: &C, phase: u32) {
        if phase == tick_phase::LATE {
            // SAFETY: the UI task runs the tick; the pages and the send cells are this crate's tables
            unsafe {
                self.tick_values(core);
                // a main screen that was built since the last pass gets the pages here
                if self.view_pages.has_new_screen(core) {
                    self.place_pages(core);
                }
            }
            // the end of a queued reload, then the next move of a project's install
            route_menu::poll(&mut self.route_change, core, &self.effects, self.ui);
        }
    }
}

impl<C: CoreApi> Reentry<C> for Fx {
    type Event = route_menu::Event;
    /// A pick and a list asked for while a call of the service runs: the UI task makes one at a time, so a few wait at most.
    const QUEUE: usize = 4;

    /// A UI callback's step, run with the owner free (a pick that arrived inside another call of the service waited for it).
    fn apply(&mut self, core: &C, event: route_menu::Event) {
        route_menu::apply(
            &mut self.route_change,
            core,
            &self.effects,
            &mut self.route_view,
            self.ui,
            event,
        );
    }
}

impl<C: CoreApi> Describe<C> for Fx {
    fn table_check(&self, _core: &C, used: &RecordMask, out: &mut TableFault) -> u32 {
        dsp_rows::table_check(&self.effects, used, out)
    }

    /// One word for each effect row of module record `who` - 1 that has a page (`route_view::describe`); none for a module with no such row.
    fn describe(core: &C, who: ConsumerId, out: &mut WordSink) {
        route_view::describe(core, who.get(), out)
    }
}

/// The records of this service in a validated `register` section (a kind number is local to its service).
unsafe fn each(reg: *const u8, f: impl FnMut(u32, *const u8)) {
    dkrt_abi::registry::each_of(reg, dkheader::name_hash("fx"), f)
}

impl<C: CoreApi> Records<C> for Fx {
    fn validate(kind: u32, bodies: &[&[u8]], report: &mut dyn FnMut(Problem)) {
        validate(kind, bodies, report)
    }

    fn scratch_bytes(&self, _core: &C, keys: &KeysCopy) -> usize {
        CollectionSize::of(keys).bytes()
    }

    fn begin(&mut self, _core: &C, module: usize, keys: &KeysCopy, scratch: &mut [u8]) {
        // SAFETY: the loader lends `scratch` for `scratch_bytes(keys)` bytes until the load's last phase returns, and every end of the load closes the collection (`OpenCollection::end`)
        // first; `size` is the one `scratch_bytes` counted
        unsafe {
            self.open_collection()
                .begin(module, &CollectionSize::of(keys), scratch)
        }
    }

    fn commit(&mut self, core: &C, module: usize, c: &ModuleCommitCtx) -> Result<(), Status> {
        let (effects, dsp) = (&self.effects, &mut self.dsp);
        let owner = ModuleOwner::of_record(module);
        // the declarations of each effect record go to its row: the record's ordinal in the module's rows, lowest first
        let mut declare = |ordinal: u32, flags: Option<u32>, par: Option<[u32; 8]>| match owner
            .and_then(|m| effects.of_module(m).nth(ordinal as usize))
        {
            Some(row) => {
                dsp.set_declared(row, flags, par);
                true
            }
            None => false,
        };
        // SAFETY: `c.sink` is the loader's sink.
        unsafe { self.open_collection.commit(core, module, c, &mut declare) }
    }

    fn check(&mut self, core: &C, step: u32, c: &CheckCtx) -> Result<(), Status> {
        if step == check_step::COUNTS {
            // the most effects the chain takes
            let mut ne = 0u32;
            // SAFETY: `c.reg` is the section the registry walker checked.
            unsafe {
                each(c.reg, |kind, _| {
                    if kind == image::KIND_EFFECT {
                        ne += 1;
                    }
                });
            }
            if ne as usize > MAX_FX {
                return Err(E_FORMAT);
            }
            Ok(())
        } else if step == check_step::EFFECTS {
            // effect pages need the blocks of `rows_info` and the device's facts; the records meet the rule of `validate` (each record, and an effect has one page)
            let mut bodies: [&[u8]; MAX_FX + 1] = [&[]; MAX_FX + 1];
            let mut n = 0;
            // SAFETY: as above; a record of this kind holds `BODY_LEN` bytes after its header.
            unsafe {
                each(c.reg, |kind, b| {
                    if kind == image::KIND_EFFECT {
                        if n <= MAX_FX {
                            bodies[n] = core::slice::from_raw_parts(b, crate::declared::BODY_LEN);
                        }
                        n += 1;
                    }
                });
            }
            if n == 0 {
                return Ok(());
            }
            // SAFETY: reads the image's table through the core
            if unsafe { image::info(core) }.is_null() {
                return Err(E_NO_REGISTRY);
            }
            let mut first = OK;
            let shown = if n < bodies.len() { n } else { bodies.len() };
            crate::declared::effects(image::KIND_EFFECT, &bodies[..shown], &mut |p: Problem| {
                if first == OK {
                    first = p.code;
                }
            });
            if first == OK {
                Ok(())
            } else {
                Err(first)
            }
        } else {
            Ok(())
        }
    }

    /// An effect record, in file order: its page, parameter rows and list entry are written (the effect's row in the chain is claimed).
    fn apply(
        &mut self,
        core: &C,
        kind: u32,
        body: &[u8],
        consumer: &Consumer<'_>,
    ) -> Result<(), Status> {
        if kind != image::KIND_EFFECT {
            return Ok(());
        }
        if body.len() < crate::declared::BODY_LEN {
            return Err(E_FORMAT);
        }
        // SAFETY: `body` holds the `BODY_LEN` bytes of a record; the pages and send cells are this crate's tables
        let index = u32::from_be_bytes([body[0], body[1], body[2], body[3]]) as usize;
        let glyphs = self.open_collection().glyphs_of(index);
        let clicks = self.open_collection().clicks_of(index);
        let Some(module) = ModuleOwner::of_byte(consumer.id().get()) else {
            return Err(E_FORMAT);
        };
        let r = unsafe { self.load_effect(core, module, body.as_ptr(), &glyphs, &clicks) };
        if r == OK {
            Ok(())
        } else {
            Err(r)
        }
    }
}

impl<C: CoreApi> DspPart<C> for Fx {
    fn check_sections(&mut self, core: &C, sec: &DspSec, job: &mut Job) -> Result<(), Status> {
        // SAFETY: `sec` was validated by the loader (the header and the section bounds); the entries are read inside it
        unsafe { dsp_rows::check_sections(core, sec, job) }
    }

    fn check_rows(&mut self, core: &C, sec: &DspSec) -> Result<(), Status> {
        // SAFETY: as above
        unsafe { dsp_rows::check_rows(core, &self.effects, sec) }
    }

    fn claim(&mut self, core: &C, c: &mut Claim) {
        let Some(module) = ModuleOwner::of_record(c.rec) else {
            return;
        };
        // SAFETY: `core` is the loader's; `c` is its claim of one module: its job entries lie in the section checked before
        unsafe {
            let limit = image::fx_free_rows(core) as usize;
            let rows = self.effects.claim(module, c.job.nfx as usize, limit);
            self.dsp.claim(c, rows);
        }
    }

    fn release(&mut self, _core: &C, module: usize) {
        if let Some(module) = ModuleOwner::of_record(module) {
            let rows = self.effects.of_module(module);
            self.dsp.release(rows);
            self.effects.release(module);
        }
    }

    fn clear(&mut self, core: &C, module: usize) -> bool {
        let Some(module) = ModuleOwner::of_record(module) else {
            return true;
        };
        let rows = self.effects.of_module(module);
        // SAFETY: the link and the table are the core's, used on the loader's task
        unsafe { self.dsp.clear(core, rows) }
    }

    fn row_step(
        &mut self,
        core: &C,
        module: usize,
        want: &mut u32,
        write: bool,
    ) -> Option<RowWrite> {
        let module = ModuleOwner::of_record(module)?;
        let rows = self.effects.of_module(module);
        // SAFETY: as above
        unsafe { self.dsp.next_step(core, rows, want, write) }
    }

    // every site but the voice's names an effect row (the master route, the send route, or a site this runtime does not know), by its byte offset in the table
    fn attribute(&mut self, core: &C, site: u32, id: u32) -> Option<usize> {
        // SAFETY: as above
        unsafe { dsp_guard::attribute(core, &self.effects, site, id) }
    }

    fn diag(&mut self, core: &C, words: &[u32; DIAG_WORDS]) {
        // SAFETY: as above
        unsafe { dsp_guard::diag(core, &self.effects, &mut self.guard, words) }
    }
}
