//! `ModuleContent`: a module's callbacks as the content of its page: `draw(arg, canvas, state)` and `input(arg, event, state)`, or without `arg` for a page that has none. Each
//! call goes through the core as the page's module (`ModuleInstance`).
use super::canvas::Canvas;
use super::canvas_c::CCanvas;
use super::input_event::{InputEvent, INPUT_EVENT_BYTES};
use super::page::NativePage;
use super::state::{State, STATE_BYTES};
use super::surface::Surface;
use super::view::Content;
use dkrt_abi::core_api::CoreApi;

/// The state the content's callbacks read and the event, on word boundaries.
#[repr(C, align(4))]
struct StateBytes([u8; STATE_BYTES]);
#[repr(C, align(4))]
struct InputBytes([u8; INPUT_EVENT_BYTES]);

/// The pointer a module reads for the word `address` of its page record (a callback or its argument).
#[inline(always)]
fn word(address: u32) -> *const u8 {
    core::ptr::without_provenance(address as usize)
}

pub struct ModuleContent<'a, C: CoreApi> {
    core: &'a C,
}

impl<'a, C: CoreApi> ModuleContent<'a, C> {
    pub fn new(core: &'a C) -> Self {
        ModuleContent { core }
    }

    /// `f(arg, first, second)` of `page`, or `f(first, second)` without `arg`. One copy for both callbacks.
    #[inline(never)]
    fn call(&self, page: &NativePage, f: u32, first: *const u8, second: *const u8) -> bool {
        let all = [word(page.arg().unwrap_or(0)), first, second];
        let args = &all[usize::from(page.arg().is_none())..];
        // SAFETY: the callbacks of a registered page are code of its module with these forms (`dk_machine_page_set_canvas`, `dk_machine_add_page`)
        unsafe { page.module().call_args(self.core, word(f).cast(), args) }
    }
}

impl<C: CoreApi, S: Surface> Content<S> for ModuleContent<'_, C> {
    fn draw(&mut self, page: &NativePage, state: &State, canvas: &mut Canvas<'_, S>) -> bool {
        let state = StateBytes(state.to_bytes());
        // the module's `dk_canvas`: its calls take it as `self` and find this canvas through it
        let c = CCanvas::new(canvas);
        self.call(page, page.draw(), c.as_ptr(), state.0.as_ptr())
    }
    fn input(&mut self, page: &NativePage, state: &State, event: &InputEvent) -> bool {
        let state = StateBytes(state.to_bytes());
        let ev = InputBytes(event.to_bytes());
        self.call(page, page.input(), ev.0.as_ptr(), state.0.as_ptr())
    }
}

#[cfg(test)]
mod tests;
