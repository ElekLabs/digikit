use super::*;
use crate::effects::fixture::{effect, ROUTE_MASTER, ROUTE_SEND};
use std::vec::Vec;

/// The saved route is used when the effect allows it; a route it does not allow, a value that is no route and no entry give the default. The open project's value goes before the device's.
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
            Route::Master,
            "no entry: the default"
        );
        core.settings
            .borrow_mut()
            .push((b"fx/route/mod0".to_vec(), std::vec![1]));
        assert_eq!(saved_route(&core, &both), Route::Send);
        assert_eq!(
            saved_route(&core, &master_only),
            Route::Master,
            "the effect no longer allows send"
        );
        *core.project.borrow_mut() = Some(Vec::new());
        assert_eq!(
            saved_route(&core, &both),
            Route::Send,
            "a project without a value: the device's"
        );
        *core.project.borrow_mut() = Some(std::vec![(b"~fx/route/mod0".to_vec(), std::vec![0])]);
        assert_eq!(saved_route(&core, &both), Route::Master);
        *core.project.borrow_mut() = None;
        core.settings.borrow_mut()[0].1 = std::vec![7];
        assert_eq!(saved_route(&core, &both), Route::Master, "7 is no route");
    }
}

/// The routes an effect may be given, by the sends pending in the settings and the cells of the image.
#[test]
fn the_routes_offered_use_pending_sends_and_the_image_cells() {
    let both = ROUTE_MASTER | ROUTE_SEND;
    let of = |allow, row, pending, cells| {
        let routes = Routes {
            allow,
            dflt: Route::Master,
        };
        offered(routes, row, pending, cells)
    };
    assert_eq!(of(both, 2, 0, 0), ROUTE_MASTER);
    assert_eq!(of(both, 2, 1, 2), both);
    assert_eq!(of(both, 2, 1, 1), ROUTE_MASTER);
    assert_eq!(of(ROUTE_SEND, 2, 1, 1), 0);
    assert_eq!(of(ROUTE_MASTER, 2, 0, 2), ROUTE_MASTER);
    assert_eq!(of(both, 2, 4, 1), both, "the row's own send is kept");
}

/// A route that cannot be given is a refusal, never another route.
#[test]
fn a_route_that_cannot_be_given_is_refused() {
    let send_only = Routes {
        allow: ROUTE_SEND,
        dflt: Route::Send,
    };
    assert_eq!(pick(send_only, None, Some(1), 0), Ok(Route::Send));
    assert!(
        pick(send_only, None, Some(1), 1).is_err(),
        "every cell is taken"
    );
    assert!(pick(send_only, None, None, 0).is_err(), "no send page");
    let both = Routes {
        allow: ROUTE_MASTER | ROUTE_SEND,
        dflt: Route::Master,
    };
    assert!(pick(both, Some(Route::Send), Some(1), 1).is_err());
    assert_eq!(
        pick(both, Some(Route::Send), None, 0),
        Ok(Route::Master),
        "no send page"
    );
    assert!(
        pick(both, Some(Route::Send), Some(0), 0).is_err(),
        "a page with no cells is full"
    );
    assert!(
        pick(send_only, None, Some(0), 0).is_err(),
        "a page with no cells is full"
    );
}
