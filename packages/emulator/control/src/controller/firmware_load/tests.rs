use super::*;

#[test]
fn a_rejected_load_keeps_the_dsp_choice() {
    let (_commands, rx) = mpsc::channel();
    let mut controller = Controller::new(rx, Config::new(None));
    let (reply, _answers) = mpsc::channel();
    let before = *controller.engine.dsp_mut();
    let params = json!({"replace": true, "dsp": !before});
    let e = controller
        .firmware_load(&Params(&params), b"not firmware".to_vec(), &reply)
        .unwrap_err();
    assert_eq!(e.code, code::FIRMWARE_REJECTED);
    assert_eq!(*controller.engine.dsp_mut(), before);
}
