use super::*;

#[test]
fn a_device_without_a_sharc_has_no_playhead_source_and_says_so_to_both_calls() {
    let _g = crate::test_lock::LOCK.lock_with_package().unwrap();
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

#[test]
fn a_peer_device_gets_the_peer_host_and_the_other_devices_theirs() {
    assert!(matches!(DeviceHost::of(DspKind::Peer), DeviceHost::Peer(_)));
    assert!(matches!(
        DeviceHost::of(DspKind::None),
        DeviceHost::Absent(_)
    ));
}

mod logging {
    use super::super::*;
    use crate::dlog;
    use crate::test_lock::LOCK;

    static mut SEEN: [[u32; 5]; 8] = [[0; 5]; 8];
    static mut SEEN_N: usize = 0;

    unsafe extern "C" fn sink(e: *const dlog::Ev) {
        // only this kind: the replay of the small ring to a new sink brings the events of earlier tests
        if (*e).kind == dkrt_sdk::logk::PLAYHEAD_REFUSED && SEEN_N < 8 {
            assert_ne!((*e).flags & dkrt_sdk::logk::F_ERROR, 0, "an error event");
            SEEN[SEEN_N] = (*e).a;
            SEEN_N += 1;
        }
    }

    // The host fixture has a SHARC device whose DSP link answers no playhead record (`dl_playhead` -1): each position is refused with NoSource.
    #[test]
    fn a_page_asking_at_every_redraw_logs_the_missing_source_once() {
        let _g = LOCK.lock_with_package().unwrap();
        unsafe {
            dlog::test_reset_sinks();
            *PLAYHEAD.get().borrow_mut() = None;
            dlog::dk_debug_log_sink_set(
                crate::test_lock::code_word(sink as *const ()) as *mut u8,
                core::ptr::null_mut(),
            );
            SEEN_N = 0;
            select(3).unwrap();
            for _ in 0..5 {
                assert_eq!(position(3), Err(Error::NoSource));
            }
            assert_eq!(SEEN_N, 1, "one event for five redraws");
            assert_eq!(SEEN[0][..2], [Error::NoSource.cause(), 3]);
            // another selection is another situation
            select(4).unwrap();
            assert_eq!(position(4), Err(Error::NoSource));
            assert_eq!(SEEN_N, 2);
            assert_eq!(SEEN[1][..2], [Error::NoSource.cause(), 4]);
            *PLAYHEAD.get().borrow_mut() = None;
        }
    }
}

mod c_face {
    use super::super::*;
    use crate::test_lock::LOCK;

    // The host fixture's DSP link has no playhead record: a read answers the NoSource status, writes no frame, and a negative track clears without a status.
    #[test]
    fn a_read_without_a_source_is_a_negative_status_and_leaves_the_frame() {
        let _g = LOCK.lock_with_package().unwrap();
        unsafe {
            *PLAYHEAD.get().borrow_mut() = None;
            let mut frame = 77u32;
            dk_playhead_select(3);
            assert_eq!(
                dk_playhead_position(3, &mut frame, core::ptr::null_mut()),
                -1
            );
            assert_eq!(frame, 77);
            assert_eq!(
                dk_playhead_position(16, &mut frame, core::ptr::null_mut()),
                -3,
                "a track no select took is not the selected one"
            );
            assert_eq!(
                dk_playhead_position(3, core::ptr::null_mut(), core::ptr::null_mut()),
                -1
            );
            dk_playhead_select(-1);
            dk_playhead_select(-1);
            *PLAYHEAD.get().borrow_mut() = None;
        }
    }
}
