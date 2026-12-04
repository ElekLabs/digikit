use super::*;

#[test]
fn job_cancel_ends_a_stepping_job_with_cancelled() {
    let (_commands, rx) = mpsc::channel();
    let mut controller = Controller::new(rx, Config::new(None));
    let (reply, result) = mpsc::channel();
    controller
        .start_job(JobKind::Steps { end: 100 }, &reply, None, json!({}), "step")
        .unwrap();
    assert_eq!(controller.cancel_job(), Some("step"));
    assert!(controller.engine.job.is_none());
    let error = result.try_recv().unwrap().unwrap_err();
    assert_eq!(error.code, code::CANCELLED);
}
