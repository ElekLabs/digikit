//! The delivery of an event to a module view.

use crate::key_flags::KeyFlags;
use crate::panel_code::PanelCode;
use crate::view_cookie::ViewCookie;

/// `route(cookie, code, flags)`: core/ui's delivery of an event to a view. The return value is ignored: the event is consumed whatever it says.
pub type RouteFn = unsafe extern "C" fn(cookie: u32, code: u32, flags: u32) -> i32;

/// The function core/ui gave (`key_route_set`).
#[derive(Clone, Copy)]
pub struct Route(RouteFn);

impl Route {
    pub const fn new(function: RouteFn) -> Self {
        Self(function)
    }

    pub fn deliver(self, cookie: ViewCookie, code: PanelCode, flags: KeyFlags) {
        // SAFETY: core/ui gave the function; it takes plain integers.
        unsafe { (self.0)(cookie.raw(), code.raw(), flags.raw()) };
    }
}
