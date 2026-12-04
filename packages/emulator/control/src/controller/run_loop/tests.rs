use super::*;

#[test]
fn a_running_job_is_published_as_working() {
    let (_commands, rx) = mpsc::channel();
    let mut controller = Controller::new(rx, Config::new(None));
    controller.publish_working();
    assert!(!controller.working.load(Ordering::Relaxed));
    let (reply, _result) = mpsc::channel();
    controller
        .start_job(JobKind::Steps { end: 1 }, &reply, None, json!({}), "step")
        .unwrap();
    controller.publish_working();
    assert!(controller.working.load(Ordering::Relaxed));
    controller.engine.job = None;
    controller.publish_working();
    assert!(!controller.working.load(Ordering::Relaxed));
}
