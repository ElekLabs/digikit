use super::*;
use crate::effects::fixture::{ROUTE_MASTER, ROUTE_SEND};

/// The routes a record allows and its default, from its flags: master unless NOMASTER, send when SEND, default send only with DEFAULT_SEND.
#[test]
fn route_flags_give_the_allowed_routes_and_the_default() {
    let got = |flags| {
        let r = routes_of(flags);
        (r.allow, r.dflt)
    };
    assert_eq!(got(0), (ROUTE_MASTER, Route::Master));
    assert_eq!(got(FXF_SEND), (ROUTE_MASTER | ROUTE_SEND, Route::Master));
    assert_eq!(got(FXF_NOMASTER | FXF_SEND), (ROUTE_SEND, Route::Master));
    assert_eq!(
        got(FXF_SEND | FXF_DEFAULT_SEND),
        (ROUTE_MASTER | ROUTE_SEND, Route::Send)
    );
}
