use super::*;
use crate::effects::fixture::effect;
use crate::route_choice::allowed_choices;

/// The routes a record allows and its default, from its flags: master unless NOMASTER, send when SEND, default send only with DEFAULT_SEND.
#[test]
fn route_flags_give_the_allowed_routes_and_the_default() {
    assert_eq!(routes_of(0), (ROUTE_MASTER, ROUTE_MASTER));
    assert_eq!(
        routes_of(FXF_SEND),
        (ROUTE_MASTER | ROUTE_SEND, ROUTE_MASTER)
    );
    assert_eq!(
        routes_of(FXF_NOMASTER | FXF_SEND),
        (ROUTE_SEND, ROUTE_MASTER)
    );
    assert_eq!(
        routes_of(FXF_SEND | FXF_DEFAULT_SEND),
        (ROUTE_MASTER | ROUTE_SEND, ROUTE_SEND)
    );
}

/// The saved route is used when the effect allows it; a route it does not allow, a value that is no route and no entry give the default.
#[test]
fn the_saved_route_falls_back_to_the_default() {
    use dkrt_test_support::FakeCore;
    let _g = crate::test_lock::hold();
    let core = FakeCore::new();
    let both = effect(1, b"mod0", ROUTE_MASTER | ROUTE_SEND, ROUTE_MASTER, false);
    let master_only = effect(1, b"mod0", ROUTE_MASTER, ROUTE_MASTER, false);
    unsafe {
        assert_eq!(
            saved_route(&core, &both),
            ROUTE_MASTER,
            "no entry: the default"
        );
        core.settings
            .borrow_mut()
            .push((b"fx/route/mod0".to_vec(), std::vec![1]));
        assert_eq!(saved_route(&core, &both), ROUTE_SEND);
        assert_eq!(
            saved_route(&core, &master_only),
            ROUTE_MASTER,
            "the effect no longer allows send"
        );
        core.settings.borrow_mut()[0].1 = std::vec![7];
        assert_eq!(saved_route(&core, &both), ROUTE_MASTER, "7 is no route");
    }
}

#[test]
fn route_choices_use_pending_sends_and_the_image_slot_limit() {
    let both = ROUTE_MASTER | ROUTE_SEND;
    assert_eq!(allowed_choices(both, 2, 0, 0), ROUTE_MASTER.into());
    assert_eq!(allowed_choices(both, 2, 1, 2), both.into());
    assert_eq!(allowed_choices(both, 2, 1, 1), ROUTE_MASTER.into());
    assert_eq!(allowed_choices(both, 2, 5, 1), both.into());
    assert_eq!(allowed_choices(ROUTE_SEND, 2, 1, 1), 0);
    assert_eq!(allowed_choices(ROUTE_MASTER, 2, 0, 2), ROUTE_MASTER.into());
}
