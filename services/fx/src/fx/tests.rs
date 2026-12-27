use super::*;
use crate::effects::Row;
use dkrt_abi::dsp::MAX_FX;
use dkrt_abi::provider::DspPart;
use dkrt_sdk::fault::DIAG_WORDS;
use dkrt_test_support::{FakeCore, ServiceCall};

/// `start_in` makes the owner in place over whatever bytes the cell holds: what it does not write must be zero bytes. A slot full of other bytes comes out as the start state: no
/// row held, no word published, nothing logged by the guard.
#[test]
fn the_owner_made_in_place_over_other_bytes_is_the_start_state() {
    let mut slot = std::boxed::Box::new(MaybeUninit::<Fx>::uninit());
    // SAFETY: the bytes of an uninitialised cell are written as raw bytes
    unsafe {
        slot.as_mut_ptr()
            .cast::<u8>()
            .write_bytes(0xa5, core::mem::size_of::<Fx>())
    };
    Fx::make_in(&mut slot, 7, crate::image::RowTables::closed());
    // SAFETY: `make_in` wrote every field
    let fx = unsafe { slot.assume_init_mut() };
    assert!(fx.effects().iter().all(|(_, row)| *row == Row::Free));
    let d = fx.dsp();
    for k in 0..MAX_FX {
        assert!(!d.published(k));
        assert_eq!(
            (d.pc(k), d.route(k), d.flags(k), d.par(k), d.amt(k)),
            (0, 0, 0, [0; 8], [0; 4])
        );
        assert_eq!(d.desc_state_mix(k), [0; 3]);
    }
    assert_eq!(fx.route_change().1, 7);
    assert!(
        fx.route_change().0.poll(&FakeCore::new()).is_none(),
        "no reload is awaited"
    );
    assert_eq!((fx.sends().used(), fx.knobs().id(0)), (0, 0));
    assert!(fx.open_collection().collection().is_empty());
    // the guard has seen nothing: the first fault is logged
    let core = FakeCore::new();
    let mut words = [0u32; DIAG_WORDS];
    words[crate::dsp_guard::D_FXFAULT] = 1 | 4 << 16;
    DspPart::diag(fx, &core, &words);
    assert!(core
        .calls()
        .iter()
        .any(|c| matches!(c, ServiceCall::Log { .. })));
}
