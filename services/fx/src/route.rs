//! A route of an effect, and what the settings and the record's flags say of it.
use crate::effects::Effect;
use crate::image::send_layout::*;
use dkrt_abi::core_api::CoreApi;

/// A route of an effect, as the list shows it. The settings byte is `byte` (0 master, 1 send).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Send,
    Master,
}

impl Route {
    /// The byte of the setting `fx/route/<id>`.
    pub fn byte(self) -> u8 {
        match self {
            Route::Send => 1,
            Route::Master => 0,
        }
    }
}

/// The routes of a record's flags word: (allowed `ROUTE_*` bits, default `ROUTE_*`). The loader has checked the word.
pub(crate) fn routes_of(flags: u32) -> (u8, u8) {
    let mut allow = 0;
    if flags & FXF_NOMASTER == 0 {
        allow |= ROUTE_MASTER;
    }
    if flags & FXF_SEND != 0 {
        allow |= ROUTE_SEND;
    }
    (
        allow,
        if flags & FXF_DEFAULT_SEND != 0 {
            ROUTE_SEND
        } else {
            ROUTE_MASTER
        },
    )
}

/// The route `effect` has in the settings, as `ROUTE_*`: the stored one when the effect allows it, else its default. UI task.
pub(crate) unsafe fn saved_route<C: CoreApi>(core: &C, effect: &Effect) -> u8 {
    let routes = effect.routes();
    let mut key = [0u8; KEY_MAX];
    let kn = effect.id().key(b"fx/route/", &mut key);
    let mut v = [0u8; 4];
    if core.settings_get(&key[..kn], &mut v) == 1 {
        let r = if v[0] == 1 {
            ROUTE_SEND
        } else if v[0] == 0 {
            ROUTE_MASTER
        } else {
            0
        };
        if r != 0 && routes.allow & r != 0 {
            return r;
        }
    }
    routes.dflt
}

#[cfg(test)]
mod tests;
