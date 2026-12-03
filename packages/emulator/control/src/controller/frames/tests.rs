use super::*;

#[test]
fn source_is_validated_before_runtime_access_with_current_as_default() {
    let (_commands, rx) = mpsc::channel();
    let mut controller = Controller::new(rx, Config::new(None));
    for params in [json!({"source":"history"}), json!({"source":true})] {
        assert_eq!(
            controller
                .rpc_framebuffer(&Params(&params))
                .unwrap_err()
                .code,
            code::BAD_PARAMS
        );
    }
    for params in [
        json!({}),
        json!({"source":"current"}),
        json!({"source":"intro"}),
    ] {
        assert_ne!(
            controller
                .rpc_framebuffer(&Params(&params))
                .unwrap_err()
                .code,
            code::BAD_PARAMS
        );
    }
}
