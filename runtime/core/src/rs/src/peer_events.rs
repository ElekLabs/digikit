//! The peer CPU's events (docs/INSTRUMENTATION.md "Peer events"): once for each UI pass, the drain of `core/peer-audio` turns what the peer wrote into its record area
//! (boot steps and ring records) into `PEER_STAGE` and `PEER_EVENT` events of the log. The module owns the format of the area and the state of the drain
//! (runtime/platform/peer-audio/src/main/events.c); this file only asks it while a log sink listens, and logs what it answers. Without a sink the drain is called
//! with `listening` 0, which is one test in the module (and the one write that clears the peer's `enable` word when the sink has gone); in an image without the module the
//! symbol is 0 and nothing is called.

use crate::dlog;
use dkrt_sdk::*;

/// `PeerLogEvent` of runtime/platform/peer-audio/src/main/events.h.
#[repr(C)]
struct PeerLogEvent {
    kind: u32,
    arg: [u32; 5],
}

extern "C" {
    // A symbol of core/peer-audio; it resolves to 0 when the module is not in the image (`[object] optional`).
    fn peer_audio_events_next(listening: u32, out: *mut PeerLogEvent) -> u32;
}

/// The most events one UI pass logs: a boot's six steps and a ring's records fit in two passes, and a pass stays short.
const PER_PASS: usize = 8;

/// Every UI-loop pass.
pub unsafe fn ui_pass() {
    type Next = unsafe extern "C" fn(u32, *mut PeerLogEvent) -> u32;
    let next: Next = peer_audio_events_next;
    if core::hint::black_box(next as usize) == 0 {
        return;
    }
    let listening = dlog::log_on();
    let mut out = PeerLogEvent { kind: 0, arg: [0; 5] };
    let mut n = 0;
    while n < PER_PASS && next(listening as u32, &mut out) != 0 {
        dlog::ev(out.kind as u16, dlog::INFO, out.arg);
        n += 1;
    }
}
