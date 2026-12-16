use super::*;

#[test]
fn a_device_without_a_sharc_has_no_playhead_source_and_says_so_to_both_calls() {
    for kind in [DspKind::Peer, DspKind::None] {
        let mut host = DeviceHost::of(kind);
        assert_eq!(host.publish(1), Err(Error::NoSource), "{kind:?}");
        assert_eq!(host.raw(), Err(Error::NoSource), "{kind:?}");
    }
}

#[test]
fn a_sharc_device_publishes_through_the_dsp_link() {
    assert!(matches!(DeviceHost::of(DspKind::Sharc), DeviceHost::Dsp(_)));
}
