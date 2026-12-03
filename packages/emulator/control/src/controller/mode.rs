//! The run mode of the controller: how it advances the guest when no job asks for a chunk.

/// Who advances the guest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The webview pump's `emu_step` (desktop scenario runs).
    Ui,
    /// Nobody; `emu_step` returns the status without stepping.
    Paused,
    /// The controller, chunk after chunk, whenever it is idle, waiting while
    /// the output audio queue is at its target (the desktop default).
    Free,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Ui => "ui",
            Mode::Paused => "paused",
            Mode::Free => "free",
        }
    }
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "ui" => Some(Mode::Ui),
            "paused" => Some(Mode::Paused),
            "free" => Some(Mode::Free),
            _ => None,
        }
    }
}
