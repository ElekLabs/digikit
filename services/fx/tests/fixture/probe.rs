//! What a test asks the owner of a `Lifecycle` it drives.
use super::FxRecipe;
use core::ptr::addr_of;
use dkrt_abi::profiles::ALL;
use dkrt_svc_fx::fx::Fx;
use dkrt_svc_fx::image;
use dkrt_test_support::contract::Lifecycle;
use dkrt_test_support::{FakeCore, Provided};
/// The module record + 1 that has a loaded effect (a page) in row `k` (0: none); the block the device tests read says the same.
pub fn page_owner(l: &Lifecycle<'_, Provided<FxRecipe>>, k: usize) -> u8 {
    let held = l
        .driver
        .with_instance(|fx| fx.effects().effect(k).map_or(0, |e| e.module().byte()));
    // SAFETY: the test holds the lock of the suite
    let published = unsafe { (*addr_of!(image::DKRT_FX_COUNTS)).page_owner[k] };
    assert_eq!(
        published, held,
        "the owner of the page, as the device tests read it"
    );
    held
}

/// The send cells in use.
pub fn sends_used(l: &Lifecycle<'_, Provided<FxRecipe>>) -> u32 {
    l.driver.with_instance(|fx| fx.sends().used())
}

/// One pass of the UI loop.
pub fn pass(l: &Lifecycle<'_, Provided<FxRecipe>>) {
    l.driver.with_instance(|fx| {
        <Fx as dkrt_abi::provider::Ticker<FakeCore>>::tick(
            fx,
            &l.core,
            dkrt_abi::service::tick_phase::LATE,
        )
    });
}

/// The id of a device with a DSP (the facts of the test device are the same for all).
pub fn any_dsp_device() -> u32 {
    ALL.iter()
        .find(|p| p.dyn_types > 0)
        .expect("a device with a DSP")
        .id
}
