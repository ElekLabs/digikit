//! A route of an effect.

/// A route of an effect, as the list shows it. The settings byte is `byte` (0 master, 1 send).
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
