use super::*;
use crate::fake_platform::FakePlatform;
use dkrt_abi::profiles;

#[test]
fn the_dsp_backend_claims_slots_once_writes_one_sequence_and_clears_only_what_was_sent() {
    let f = FakePlatform::new(profiles::DT2);
    let mut d = DspInstaller::new();
    let area = 0x2000_0000;
    unsafe {
        d.install(
            &f,
            7,
            &DspItems {
                slots: &[(0, 0xb80100), (1, 0xb80140)],
            },
        )
        .unwrap()
    };
    // a slot has one owner, in another record and twice in one list; an index outside the block is out of range
    assert_eq!(
        unsafe { d.install(&f, 8, &DspItems { slots: &[(1, 5)] }) },
        Err(E_PLAN_OWNER)
    );
    assert_eq!(
        unsafe {
            d.install(
                &f,
                8,
                &DspItems {
                    slots: &[(2, 5), (2, 6)],
                },
            )
        },
        Err(E_PLAN_OWNER)
    );
    assert_eq!(
        unsafe {
            d.install(
                &f,
                8,
                &DspItems {
                    slots: &[(DSP_SLOT_WORDS, 5)],
                },
            )
        },
        Err(E_RANGE)
    );
    assert_eq!(
        (d.count(), d.claimed(8)),
        (2, false),
        "a refused install claims nothing"
    );
    // nothing was sent: nothing to clear
    assert!(d.clear_sequence(7, area).is_none());
    // one sequence of window 0 steps; the slot block lies directly below the area
    let s = d.sequence(7, area).unwrap();
    assert_eq!(s.n, 2);
    assert_eq!(
        (s.steps[0].win, s.steps[0].at, s.steps[0].value),
        (0, area - 64, 0xb80100)
    );
    assert_eq!(
        (s.steps[1].win, s.steps[1].at, s.steps[1].value),
        (0, area - 64 + 4, 0xb80140)
    );
    // sent: the clear is the same words with zeros
    let z = d.clear_sequence(7, area).unwrap();
    assert_eq!(
        (z.n, z.steps[0].at, z.steps[0].value, z.steps[1].value),
        (2, area - 64, 0, 0)
    );
    unsafe { d.restore(&f, 7) };
    assert_eq!((d.count(), d.claimed(7)), (0, false));
    assert!(d.sequence(7, area).is_none());
    // the platform saw nothing: the DSP backend writes through the link, not through the ColdFire
    assert!(f.calls.borrow().is_empty());
}
