//! The services whose memory is still held at the end of a change: `Rt::sweep` asks them again.
use super::*;

/// A service whose start is refused while a worker job of it runs cannot be taken off the arena yet: no other path asks it again.
#[test]
fn the_sweep_frees_the_memory_of_a_service_that_could_not_leave_at_once() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        crate::worker::test_reset();
        let mut l = staged_boot(service_file(&svc_table(), 0), consumer_file(&user_table()));
        l.find_providers(1);
        // the service posts a job, and its commit is then refused (it declares nothing)
        l.m.init = Init::PostsRunningJob;
        let mut rt = boot_selection(&mut l, &[PATH]);
        assert_eq!(
            records::module(PROVIDER_BASE).used,
            1,
            "the block is kept while the worker runs its job"
        );
        assert_eq!(rt.sweep(), E_BUSY, "the job still runs");
        assert_eq!(records::module(PROVIDER_BASE).used, 1);
        crate::worker::test_pump();
        crate::worker::test_pump();
        assert_eq!(rt.sweep(), OK);
        assert_eq!(records::module(PROVIDER_BASE).used, 0);
        assert!(holds_only_rows(&l.m.live), "the arena has its bytes back");
        assert_eq!(rt.sweep(), OK, "nothing is left to ask");
        // and the record is free for the service to come up again
        l.m.init = svc_init();
        assert_eq!(rt.live_load(0, PATH.as_ptr()), OK);
        crate::worker::test_reset();
    }
}
