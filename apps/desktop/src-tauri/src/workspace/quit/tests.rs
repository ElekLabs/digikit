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
