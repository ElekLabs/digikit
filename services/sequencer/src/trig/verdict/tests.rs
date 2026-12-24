use super::*;

#[test]
fn play_continues_and_skip_consumes_with_no_event() {
    assert_eq!(Verdict::Play.action(), Action::Continue);
    assert_eq!(
        Verdict::Skip.action(),
        Action::Consumed(TrigBuild::NO_EVENT)
    );
}
