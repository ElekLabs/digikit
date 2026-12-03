use super::*;

#[test]
fn a_running_peer_cpu_boots_cold_and_the_responder_keeps_the_cache() {
    assert!(
        !boot_cache_applies(true, true),
        "peer CPU with the DSP choice on"
    );
    assert!(boot_cache_applies(false, true), "responder");
    assert!(boot_cache_applies(true, false), "no peer CPU");
    assert!(boot_cache_applies(false, false));
}
