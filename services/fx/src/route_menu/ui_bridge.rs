//! The popup glue: the owner's calls into the UI of the service file (`dks/src/ui.rs`), which exists on the ColdFire only.
use super::Event;
use super::RouteMenu;
use crate::effects::Effects;
use crate::route_change::RouteChange;
use crate::route_view::RouteView;
use dkrt_abi::core_api::CoreApi;

/// The UI of core/ui for the owner's `Reentry::apply` and tick: the functions of the service file (`dks/src/ui.rs`), linked with this crate. A host build has none.
#[cfg(target_arch = "m68k")]
mod handle {
    use crate::route_menu::{Line, Step, Ui};
    extern "C" {
        fn dk_fx_ui_choice(
            ui: usize,
            title: *const Line,
            items: *const Line,
            n: usize,
            step: u32,
        ) -> bool;
        fn dk_fx_ui_toast(ui: usize, text: *const Line);
    }
    pub struct HandleUi(pub usize);
    impl Ui for HandleUi {
        fn choice(&mut self, title: &Line, items: &[Line], step: Step) -> bool {
            // SAFETY: the pointers are live for the call
            unsafe { dk_fx_ui_choice(self.0, title, items.as_ptr(), items.len(), step as u32) }
        }
        fn toast(&mut self, text: &Line) {
            // SAFETY: as above
            unsafe { dk_fx_ui_toast(self.0, text) }
        }
    }
}
#[cfg(target_arch = "m68k")]
use handle::HandleUi;

/// Run `event` with the UI of `handle` (the `ui` of the owner): nothing for no UI.
pub(crate) fn apply<C: CoreApi>(
    change: &mut RouteChange,
    core: &C,
    effects: &Effects,
    view: &mut RouteView,
    handle: usize,
    event: Event,
) {
    #[cfg(target_arch = "m68k")]
    {
        if handle != 0 {
            RouteMenu::run(change, core, effects, view, &mut HandleUi(handle), event);
        }
    }
    #[cfg(not(target_arch = "m68k"))]
    {
        let _ = (change, core, effects, view, handle, event);
    }
}

/// The end of the reload that was queued, as a toast of `handle`, then the next move a project's install asked for. Both run with no UI too.
pub(crate) fn poll<C: CoreApi>(
    change: &mut RouteChange,
    core: &C,
    effects: &Effects,
    handle: usize,
) {
    if let Some(finished) = change.poll(core) {
        toast(handle, &RouteMenu::end_of(&finished));
    }
    if let Some(finished) = change.advance(core, effects) {
        toast(handle, &RouteMenu::end_of(&finished));
    }
}

/// The toasts a host build was asked to show: it has no UI, and a test counts them.
#[cfg(not(target_arch = "m68k"))]
pub static HOST_TOASTS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

/// Show `text` as a toast with the UI of `handle`; nothing for no UI.
pub(crate) fn toast(handle: usize, text: &super::Line) {
    #[cfg(target_arch = "m68k")]
    {
        use super::Ui;
        if handle != 0 {
            HandleUi(handle).toast(text);
        }
    }
    #[cfg(not(target_arch = "m68k"))]
    {
        let _ = (handle, text);
        HOST_TOASTS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
    }
}

/// The UI handle of the FX ROUTING popups, from the service file (`dks/src/ui.rs`: `dk_ui_open`, an optional import): 0 when the image has no UI. A host build has no
/// file, so none.
pub(crate) fn attach() -> usize {
    #[cfg(target_arch = "m68k")]
    {
        extern "C" {
            fn dk_fx_ui_attach() -> usize;
        }
        // SAFETY: a function of the service file, linked with this crate; `init` runs it in the UI task
        unsafe { dk_fx_ui_attach() }
    }
    #[cfg(not(target_arch = "m68k"))]
    {
        0
    }
}
