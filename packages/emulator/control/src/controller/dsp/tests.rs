use super::*;

#[test]
fn ddr_monitor_bad_params_are_rejected_before_runtime_access() {
    let (_commands, rx) = mpsc::channel();
    let mut controller = Controller::new(rx, Config::new(None));
    for params in [
        json!({"action":"unknown"}),
        json!({"action":3}),
        json!({"action":"arm"}),
        json!({"action":"arm","start":0x80000000u64,"end":0x100000000u64}),
        json!({"action":"arm","start":0x7fffffffu64,"end":0x80000004u64}),
        json!({"action":"arm","start":0x80000000u64,"end":0x80000000u64}),
        json!({"action":"arm","start":0x80000000u64,"end":0xa0000001u64}),
    ] {
        assert_eq!(
            controller
                .rpc_dsp_ddr_monitor(&Params(&params))
                .unwrap_err()
                .code,
            code::BAD_PARAMS
        );
    }
    // Omitted action is status, and valid commands reach the ordinary
    // no-firmware error rather than being rejected as malformed.
    for params in [
        json!({}),
        json!({"action":"clear"}),
        json!({"action":"disarm"}),
        json!({"action":"arm","start":0x80000000u64,"end":0xa0000000u64}),
    ] {
        assert_ne!(
            controller
                .rpc_dsp_ddr_monitor(&Params(&params))
                .unwrap_err()
                .code,
            code::BAD_PARAMS
        );
    }
}
