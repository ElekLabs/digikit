use super::*;

#[test]
fn a_request_is_held_for_the_page_once_and_goes_on_when_the_page_says_quit() {
    let quit = Quit::default();
    let Request::Ask(id) = quit.request() else {
        panic!("the first request asks the page");
    };
    assert_eq!(quit.request(), Request::Wait, "a second one waits");
    quit.ack();
    assert!(!quit.expired(id), "an acknowledged request does not expire");
    assert!(quit.answer(true));
    assert_eq!(
        quit.request(),
        Request::Allow,
        "the quit itself goes through"
    );
    // A request after the acknowledgement asks again, and the acknowledged one stays with the page.
    let quit = Quit::default();
    assert!(matches!(quit.request(), Request::Ask(_)));
    quit.ack();
    let Request::Ask(second) = quit.request() else {
        panic!("the page is asked again");
    };
    quit.ack();
    assert!(!quit.expired(second));
    assert!(quit.answer(true));
}

#[test]
fn staying_lets_the_next_request_ask_again_and_a_page_that_never_answers_lets_the_quit_go_on() {
    let quit = Quit::default();
    let Request::Ask(first) = quit.request() else {
        panic!()
    };
    quit.ack();
    assert!(!quit.answer(false));
    let Request::Ask(second) = quit.request() else {
        panic!("Cancel ends the request");
    };
    assert_ne!(first, second);
    assert!(
        !quit.expired(first),
        "a deadline of an older request is not this one's"
    );
    assert!(quit.expired(second), "no acknowledgement in time");
    assert_eq!(quit.request(), Request::Allow);
}

#[test]
fn a_page_that_reloads_while_asked_is_asked_again() {
    let quit = Quit::default();
    let Request::Ask(first) = quit.request() else {
        panic!()
    };
    quit.ack();
    quit.listen();
    let Request::Ask(second) = quit.request() else {
        panic!("a reload forgets the question");
    };
    assert_ne!(first, second);
    assert!(
        !quit.expired(first),
        "the old deadline is not the new one's"
    );
}

#[test]
fn a_request_while_the_page_decides_asks_again_and_a_page_that_does_not_acknowledge_it_lets_the_quit_go_on()
 {
    let quit = Quit::default();
    let Request::Ask(first) = quit.request() else {
        panic!()
    };
    quit.ack();
    let Request::Ask(second) = quit.request() else {
        panic!("the page is asked again");
    };
    assert_ne!(first, second);
    assert!(!quit.expired(first), "the first deadline is over");
    assert_eq!(
        quit.request(),
        Request::Wait,
        "until it answers, the deadline runs"
    );
    assert!(
        quit.expired(second),
        "no acknowledgement of the second request"
    );
    assert_eq!(quit.request(), Request::Allow);
}

#[test]
fn a_page_that_starts_after_the_quit_was_approved_does_not_undo_it() {
    let quit = Quit::default();
    assert!(quit.answer(true));
    quit.listen();
    assert_eq!(quit.request(), Request::Allow);
}

#[test]
fn a_failed_decision_takes_the_fallback_and_the_exit() {
    let quit = Quit::default();
    assert!(matches!(quit.request(), Request::Ask(_)));
    quit.ack();
    assert!(quit.fail(), "the failure exits");
    assert_eq!(quit.request(), Request::Allow, "the exit is not held back");
}

#[test]
fn only_the_pages_own_decision_leaves_the_exit_fallback_nothing_to_keep() {
    // no quit was asked for (Quit in the Dock, a logout)
    let quit = Quit::default();
    assert!(!quit.page_decided());
    // the page is still deciding
    assert!(matches!(quit.request(), Request::Ask(_)));
    quit.ack();
    assert!(!quit.page_decided());
    quit.answer(true);
    assert!(quit.page_decided());
    // the page's decision failed
    let quit = Quit::default();
    assert!(matches!(quit.request(), Request::Ask(_)));
    quit.fail();
    assert!(!quit.page_decided());
    // the page never answered
    let quit = Quit::default();
    let Request::Ask(id) = quit.request() else {
        panic!()
    };
    assert!(quit.expired(id));
    assert!(!quit.page_decided());
}
