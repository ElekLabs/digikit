use super::BootLog;
use serde_json::json;

#[test]
fn a_boot_after_a_guest_reset_is_a_restart_and_the_next_load_is_not() {
    let mut boots = BootLog::default();
    let reset = json!({"kind": "cpu.reset", "restart": "cold boot started"});
    let ended =
        json!({"kind": "firmware.loaded", "ok": true, "seconds": 12.34, "dsp_start_seconds": 3.0});
    assert_eq!(boots.line(&reset), None);
    assert_eq!(
        boots.line(&ended).unwrap(),
        "Guest booted (restart asked for by the firmware): 12.3 s, DSP start 3.0 s"
    );
    assert!(boots.line(&ended).unwrap().contains("(firmware load)"));
    let reused = json!({"kind": "firmware.loaded", "ok": true, "seconds": 2.0, "dsp_start_seconds": 0.1,
        "dsp_start_reused": true});
    assert!(
        boots
            .line(&reused)
            .unwrap()
            .ends_with("DSP start 0.1 s (reused)")
    );
}

#[test]
fn a_load_applied_in_place_is_no_boot() {
    let mut boots = BootLog::default();
    let hot = json!({"kind": "firmware.loaded", "ok": true, "start_used": "hot"});
    assert_eq!(boots.line(&hot), None);
}
