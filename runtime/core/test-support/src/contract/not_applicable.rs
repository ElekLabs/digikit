//! The parts of a case that did not apply to a service, each with its reason. A case that skips a check says so here instead of passing without a word: the shared suite prints
//! what the case collected (`take`), and the old entry prints it at the end of its run.
use std::cell::RefCell;
use std::string::String;
use std::vec::Vec;

thread_local! {
    static SKIPPED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// The part `what` of a case did not apply to the service `service`, for `why` (a fact of the fixture or the manifest, never a guess).
pub fn not_applicable(service: &str, what: &str, why: &str) {
    SKIPPED.with(|s| {
        s.borrow_mut()
            .push(std::format!("{service}: {what}: {why}"))
    });
}

/// What did not apply since the last call, in order.
pub fn take() -> Vec<String> {
    SKIPPED.with(|s| core::mem::take(&mut *s.borrow_mut()))
}
