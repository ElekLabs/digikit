use super::*;

#[test]
fn a_running_job_is_published_as_working() {
    let (_commands, rx) = mpsc::channel();
    let mut controller = Controller::new(rx, Config::new(None));
    controller.publish_working();
    assert!(!controller.working.load(Ordering::Relaxed));
    let (reply, _result) = mpsc::channel();
    controller.job = Some(Job {
        kind: JobKind::Steps { end: 1 },
        flash_boot: None,
        reply,
        started: Instant::now(),
        wall_limit: None,
        partial: json!({}),
        label: "step",
    });
    controller.publish_working();
    assert!(controller.working.load(Ordering::Relaxed));
    controller.job = None;
    controller.publish_working();
    assert!(!controller.working.load(Ordering::Relaxed));
}
