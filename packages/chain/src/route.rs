//! `Route`: where an effect runs, and the numbers of that choice.

/// A route. The discriminant is the wire number (a setting byte, a row word); [`Route::bit`] is the mask bit a module's allowed set uses.
/// Existing values keep their numbers: master is wire 0 and bit 1, send is wire 1 and bit 2. `Track` is not exposed to the SDK yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
#[non_exhaustive]
pub enum Route {
    /// The effect processes the master mix.
    Master = 0,
    /// The effect runs on a send bus.
    Send = 1,
    /// The effect is inserted on a track.
    Track = 2,
}

impl Route {
    /// Every route, in wire order.
    pub const ALL: [Route; 3] = [Route::Master, Route::Send, Route::Track];
    /// The mask of every route.
    pub const ALL_BITS: u8 = 0b111;

    /// The wire number: 0 master, 1 send, 2 track.
    pub const fn wire(self) -> u8 {
        self as u8
    }

    /// The mask bit: 1 master, 2 send, 4 track.
    pub const fn bit(self) -> u8 {
        1 << (self as u8)
    }

    /// The route of a wire number.
    pub const fn from_wire(wire: u8) -> Option<Route> {
        match wire {
            0 => Some(Route::Master),
            1 => Some(Route::Send),
            2 => Some(Route::Track),
            _ => None,
        }
    }

    /// The route of a mask with exactly one known bit set.
    pub const fn from_bit(bit: u8) -> Option<Route> {
        match bit {
            1 => Some(Route::Master),
            2 => Some(Route::Send),
            4 => Some(Route::Track),
            _ => None,
        }
    }

    /// The name in device data.
    pub const fn name(self) -> &'static str {
        match self {
            Route::Master => "master",
            Route::Send => "send",
            Route::Track => "track",
        }
    }

    /// The route named so.
    pub fn from_name(name: &str) -> Option<Route> {
        Route::ALL.into_iter().find(|r| r.name() == name)
    }

    /// Whether the route's bit is in `mask`.
    pub const fn in_mask(self, mask: u8) -> bool {
        mask & self.bit() != 0
    }

    /// The mask of a list of routes.
    pub fn mask_of(routes: &[Route]) -> u8 {
        routes.iter().fold(0, |m, r| m | r.bit())
    }
}

#[cfg(test)]
mod tests;
