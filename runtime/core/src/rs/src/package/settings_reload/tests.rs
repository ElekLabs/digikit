use super::*;
use std::vec::Vec;

/// A scripted system: module ids by record (`None`: not loaded), the live job, and the answers of the next queueing.
struct Fake {
    names: [Option<&'static [u8]>; dkrt_abi::REC_CEIL],
    phase: u32,
    result: i32,
    queue_answer: i32,
    queued: Vec<usize>,
    /// The record whose SETTINGS page is open.
    held: Option<usize>,
}
impl Fake {
    fn new() -> Fake {
        Fake {
            names: [None; dkrt_abi::REC_CEIL],
            phase: 0,
            result: OK,
            queue_answer: OK,
            queued: Vec::new(),
            held: None,
        }
    }
    fn with(mut self, rec: usize, id: &'static [u8]) -> Fake {
        self.names[rec] = Some(id);
        self
    }
}
impl System for Fake {
    fn job(&mut self) -> JobState {
        JobState {
            phase: self.phase,
            result: self.result,
        }
    }
    unsafe fn queue_reload(&mut self, rec: usize) -> i32 {
        self.queued.push(rec);
        if self.queue_answer == OK {
            self.phase = 1;
        }
        self.queue_answer
    }
    fn rec_of(&self, id: &[u8]) -> Option<usize> {
        self.names.iter().position(|n| *n == Some(id))
    }
    fn named(&self, rec: usize, id: &[u8]) -> bool {
        self.names[rec] == Some(id)
    }
    fn loaded(&self, rec: usize) -> bool {
        self.names[rec].is_some()
    }
    fn held(&self, rec: usize) -> bool {
        self.held == Some(rec)
    }
}

/// The passes `poll` waits after a refusal, run out (the wait counts down on polls while a module waits; the test only needs them gone).
unsafe fn wait_out(q: &mut ReloadQueue, _f: &mut Fake) {
    for m in q.mods.iter_mut() {
        m.wait = 0;
    }
}

#[test]
fn only_a_loaded_module_that_opened_its_settings_waits_for_a_reload() {
    let f = Fake::new().with(0, b"test/a").with(1, b"test/b");
    let mut q = ReloadQueue::new();
    q.note_opened(0);
    q.changed(&f, b"test/a");
    q.changed(&f, b"test/b");
    q.changed(&f, b"test/unknown");
    assert!(q.mods[0].pending && !q.mods[1].pending);
    assert_eq!(q.mods.iter().filter(|m| m.pending).count(), 1);
}

#[test]
fn the_provider_going_away_clears_the_waits_and_the_queued_job() {
    let mut f = Fake::new().with(0, b"test/a");
    let mut q = ReloadQueue::new();
    q.note_opened(0);
    q.changed(&f, b"test/a");
    unsafe { q.poll(&mut f) };
    assert!(q.queued.is_some());
    q.forget_all();
    assert!(q.queued.is_none() && !q.mods[0].pending);
    // the job that ends now is nobody's
    f.phase = 2;
    unsafe { q.poll(&mut f) };
    assert!(f.queued == [0]);
}

#[test]
fn an_unloaded_record_forgets_that_it_opened_its_settings_and_a_wait_for_the_old_module() {
    let f = Fake::new().with(0, b"test/a");
    let mut q = ReloadQueue::new();
    q.note_opened(0);
    q.changed(&f, b"test/a");
    q.note_unloaded(0);
    assert!(!q.mods[0].opened && !q.mods[0].pending);
    // another module loaded into the record has not opened its settings
    q.changed(&f, b"test/a");
    assert!(!q.mods[0].pending);
}

#[test]
fn the_unload_of_the_reload_job_itself_keeps_its_wait() {
    let mut f = Fake::new().with(0, b"test/a");
    let mut q = ReloadQueue::new();
    q.note_opened(0);
    q.changed(&f, b"test/a");
    unsafe { q.poll(&mut f) };
    q.note_unloaded(0);
    assert!(q.mods[0].pending);
    // between the teardown and the new `init` a change still counts for the module: the record has no loaded module, its name stays
    let g = q.mods[0].generation;
    struct Gone;
    impl System for Gone {
        fn job(&mut self) -> JobState {
            JobState {
                phase: 1,
                result: OK,
            }
        }
        unsafe fn queue_reload(&mut self, _: usize) -> i32 {
            OK
        }
        fn rec_of(&self, _: &[u8]) -> Option<usize> {
            None
        }
        fn named(&self, _: usize, id: &[u8]) -> bool {
            id == b"test/a"
        }
        fn loaded(&self, _: usize) -> bool {
            false
        }
        fn held(&self, _: usize) -> bool {
            false
        }
    }
    q.changed(&Gone, b"test/a");
    assert_eq!(q.mods[0].generation, g.wrapping_add(1));
}

#[test]
fn a_reload_that_ends_well_clears_the_wait() {
    let mut f = Fake::new().with(0, b"test/a");
    let mut q = ReloadQueue::new();
    q.note_opened(0);
    q.changed(&f, b"test/a");
    unsafe {
        q.poll(&mut f);
        assert_eq!(f.queued, [0]);
        // the job runs
        q.poll(&mut f);
        f.phase = 2;
        q.poll(&mut f);
    }
    assert!(!q.mods[0].pending && q.queued.is_none());
}

#[test]
fn a_change_while_the_job_runs_is_not_erased_by_its_end() {
    let mut f = Fake::new().with(0, b"test/a");
    let mut q = ReloadQueue::new();
    q.note_opened(0);
    q.changed(&f, b"test/a");
    unsafe {
        q.poll(&mut f);
        // a second change names the module while its job runs
        q.changed(&f, b"test/a");
        f.phase = 2;
        q.poll(&mut f);
    }
    assert!(
        q.mods[0].pending,
        "the new values were not loaded by that job"
    );
    // the next job takes them
    unsafe { q.poll(&mut f) };
    assert_eq!(f.queued, [0, 0]);
}

#[test]
fn a_reload_refused_while_the_transport_plays_waits_for_it_and_counts_for_no_try() {
    let mut f = Fake::new().with(0, b"test/a");
    let mut q = ReloadQueue::new();
    q.note_opened(0);
    q.changed(&f, b"test/a");
    unsafe {
        // the job ends with the refusal, five times over: more than the tries allowed
        for _ in 0..5 {
            q.poll(&mut f);
            f.phase = 2;
            f.result = E_RELOAD_PLAYING;
            q.poll(&mut f);
            wait_out(&mut q, &mut f);
        }
        assert!(q.mods[0].pending);
        assert_eq!(q.mods[0].tries, 0);
        // the transport stops
        f.result = OK;
        q.poll(&mut f);
        f.phase = 2;
        q.poll(&mut f);
    }
    assert!(!q.mods[0].pending);
    assert_eq!(f.queued.len(), 6);
}

#[test]
fn another_refusal_is_dropped_after_three_tries() {
    let mut f = Fake::new().with(0, b"test/a");
    let mut q = ReloadQueue::new();
    q.note_opened(0);
    q.changed(&f, b"test/a");
    f.queue_answer = dkrt_sdk::E_CARD_BUSY;
    unsafe {
        for _ in 0..3 {
            assert!(q.mods[0].pending);
            q.poll(&mut f);
            wait_out(&mut q, &mut f);
        }
    }
    assert!(!q.mods[0].pending);
    assert_eq!(f.queued.len(), 3);
}

#[test]
fn a_module_marked_by_name_is_reloaded_at_stop_without_having_opened_its_settings() {
    let mut f = Fake::new().with(0, b"test/a").with(1, b"test/b");
    let mut q = ReloadQueue::new();
    // neither module called `dk_settings_open`
    q.reload_when_possible(&f, b"test/a");
    q.reload_when_possible(&f, b"test/unknown");
    assert!(q.mods[0].pending && !q.mods[1].pending);
    unsafe {
        // the transport plays: refused five times over, no try is counted
        for _ in 0..5 {
            q.poll(&mut f);
            f.phase = 2;
            f.result = E_RELOAD_PLAYING;
            q.poll(&mut f);
            wait_out(&mut q, &mut f);
        }
        assert!(q.mods[0].pending);
        assert_eq!(q.mods[0].tries, 0);
        // the transport stops
        f.result = OK;
        q.poll(&mut f);
        f.phase = 2;
        q.poll(&mut f);
    }
    assert!(!q.mods[0].pending);
    assert_eq!(f.queued, [0, 0, 0, 0, 0, 0]);
}

#[test]
fn a_module_marked_by_name_follows_the_retry_count_of_other_refusals() {
    let mut f = Fake::new().with(0, b"test/a");
    let mut q = ReloadQueue::new();
    q.reload_when_possible(&f, b"test/a");
    f.queue_answer = dkrt_sdk::E_CARD_BUSY;
    unsafe {
        for _ in 0..3 {
            assert!(q.mods[0].pending);
            q.poll(&mut f);
            wait_out(&mut q, &mut f);
        }
    }
    assert!(!q.mods[0].pending);
    assert_eq!(f.queued.len(), 3);
}

#[test]
fn a_module_marked_again_after_its_reload_was_dropped_is_pending_and_reloads() {
    let mut f = Fake::new().with(0, b"test/a");
    let mut q = ReloadQueue::new();
    q.reload_when_possible(&f, b"test/a");
    f.queue_answer = dkrt_sdk::E_CARD_BUSY;
    unsafe {
        for _ in 0..3 {
            q.poll(&mut f);
            wait_out(&mut q, &mut f);
        }
    }
    assert!(!q.mods[0].pending, "dropped after three tries");
    assert_eq!(f.queued.len(), 3);
    // a later change marks it again, and the refusal is gone
    q.reload_when_possible(&f, b"test/a");
    assert!(q.mods[0].pending);
    assert_eq!(q.mods[0].tries, 0);
    f.queue_answer = OK;
    unsafe {
        wait_out(&mut q, &mut f);
        q.poll(&mut f);
        f.phase = 2;
        q.poll(&mut f);
        q.poll(&mut f);
    }
    assert!(!q.mods[0].pending);
    assert_eq!(f.queued.len(), 4);
}

#[test]
fn a_module_that_is_gone_is_not_waited_for() {
    let mut f = Fake::new().with(0, b"test/a");
    let mut q = ReloadQueue::new();
    q.note_opened(0);
    q.changed(&f, b"test/a");
    f.names[0] = None;
    unsafe { q.poll(&mut f) };
    assert!(!q.mods[0].pending && f.queued.is_empty());
}

#[test]
fn a_module_marked_when_possible_while_its_own_reload_runs_is_not_reloaded_again() {
    // marked before its job starts: one reload
    let mut f = Fake::new().with(0, b"test/a");
    let mut q = ReloadQueue::new();
    q.reload_when_possible(&f, b"test/a");
    unsafe {
        q.poll(&mut f);
        f.phase = 2;
        q.poll(&mut f);
        q.poll(&mut f);
    }
    assert!(!q.mods[0].pending);
    assert_eq!(f.queued, [0]);
    // marked while its job runs (the key is saved before the mark, so the running job carries it): still one reload
    let mut f = Fake::new().with(0, b"test/a");
    let mut q = ReloadQueue::new();
    q.note_opened(0);
    q.changed(&f, b"test/a");
    unsafe {
        q.poll(&mut f);
        q.reload_when_possible(&f, b"test/a");
        f.phase = 2;
        q.poll(&mut f);
        q.poll(&mut f);
    }
    assert!(
        !q.mods[0].pending,
        "the end of the running job clears the wait"
    );
    assert_eq!(f.queued, [0], "no second reload");
}

#[test]
fn a_reload_refused_for_an_open_page_waits_until_it_closes_and_counts_for_no_try() {
    let mut f = Fake::new().with(0, b"test/a");
    let mut q = ReloadQueue::new();
    q.reload_when_possible(&f, b"test/a");
    f.queue_answer = E_RELOAD_MENUS;
    unsafe {
        for _ in 0..5 {
            q.poll(&mut f);
            wait_out(&mut q, &mut f);
        }
        assert!(q.pending());
        assert_eq!(q.mods[0].tries, 0);
        // the page is left
        f.queue_answer = OK;
        q.poll(&mut f);
        f.phase = 2;
        q.poll(&mut f);
    }
    assert!(!q.pending());
}

#[test]
fn a_module_that_waits_holds_no_other_back() {
    let mut f = Fake::new().with(0, b"test/a").with(1, b"test/b");
    let mut q = ReloadQueue::new();
    q.reload_when_possible(&f, b"test/a");
    q.reload_when_possible(&f, b"test/b");
    f.queue_answer = E_RELOAD_MENUS;
    unsafe {
        q.poll(&mut f);
        f.queue_answer = OK;
        q.poll(&mut f);
    }
    assert_eq!(f.queued, [0, 1], "the second goes while the first waits");
}

#[test]
fn a_module_whose_page_is_open_gets_no_job_until_the_page_is_left() {
    let mut f = Fake::new().with(0, b"test/a");
    let mut q = ReloadQueue::new();
    q.reload_when_possible(&f, b"test/a");
    f.held = Some(0);
    unsafe {
        for _ in 0..300 {
            q.poll(&mut f);
        }
        assert!(f.queued.is_empty() && q.pending());
        f.held = None;
        q.poll(&mut f);
    }
    assert_eq!(f.queued, [0]);
}
