use super::*;
use crate::engine::JobKind;

#[test]
fn usb_midi_with_an_epoch_requires_the_same_idle_runtime() {
    let (_commands, rx) = mpsc::channel();
    let mut controller = Controller::new(rx, Config::new(None));
    *controller.engine.epoch_mut() = 4;
    let current = json!({"epoch": 4, "bytes": "f0f7"});
    let stale = json!({"epoch": 3, "bytes": "f0f7"});
    let unscoped = json!({"bytes": "f0f7"});
    let (reply, _result) = mpsc::channel();
    controller
        .start_job(&reply, |engine| {
            Ok(engine.start_test_job(JobKind::Steps { end: 1 }, "step"))
        })
        .unwrap();

    for (method, params, expected) in [
        ("midi.usb.in", &stale, code::STALE_SESSION),
        ("midi.usb.in", &current, code::BUSY),
        ("midi.usb.in", &unscoped, code::NO_FIRMWARE),
        ("midi.in", &stale, code::NO_FIRMWARE),
    ] {
        let error = controller.rpc_midi_in(method, &Params(params)).unwrap_err();
        assert_eq!(error.code, expected);
    }
    *controller.engine.job_mut() = None;
    let error = controller
        .rpc_midi_in("midi.usb.in", &Params(&current))
        .unwrap_err();
    assert_eq!(error.code, code::NO_FIRMWARE);
}
