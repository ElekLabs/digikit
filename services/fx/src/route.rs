//! A route of an effect: the one `Route` of `dkdevice-model`, and what a record's flags say of it. The setting byte of a route is `Route::wire` (0 master, 1 send).
use crate::effects::Routes;
use crate::image::send_layout::*;
pub use dkdevice_model::chain::Route;

/// The routes of a record's flags word: the routes it allows and its default. The loader has checked the word.
pub(crate) fn routes_of(flags: u32) -> Routes {
    let mut allow = 0;
    if flags & FXF_NOMASTER == 0 {
        allow |= Route::Master.bit();
    }
    if flags & FXF_SEND != 0 {
        allow |= Route::Send.bit();
    }
    Routes {
        allow,
        dflt: if flags & FXF_DEFAULT_SEND != 0 {
            Route::Send
        } else {
            Route::Master
        },
    }
}

#[cfg(test)]
mod tests;
