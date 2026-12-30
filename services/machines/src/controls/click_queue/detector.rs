//! The click detector: tells a click of an encoder from a press and a turn.
/// The encoders of a page (`ENC1` to `ENC8`); encoder `e` is the logical key `ENC1 + e`.
pub const ENCODERS: u32 = 8;
/// Flag bits of a key event (`event+0x10`).
pub const F_PRESS: u32 = 0x01;
pub const F_CHORD: u32 = 0x02;
pub const F_REPEAT: u32 = 0x08;
pub const F_RELEASE: u32 = 0x10;

pub(super) const NONE: u32 = 0xff;

/// Tells a click from a press and a turn. Pure state, no firmware access.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Detector {
    /// The firmware key id of the click of encoder 0 (the device's `ENC1`, from the device profile); encoder `e` is `first + e`. 0: the device has no encoder keys, so no click.
    first: u32,
    /// The encoder whose press is waiting for its release (`NONE`: no press).
    enc: u32,
    view: usize,
    turned: bool,
}

impl Detector {
    /// A detector that sees no encoder click until [`Detector::bind`] gives it the device's key ids.
    pub const fn new() -> Self {
        Detector::with_first(0)
    }

    /// A detector for a device whose encoder 0 click is the firmware key id `first`.
    pub const fn with_first(first: u32) -> Self {
        Detector {
            first,
            enc: NONE,
            view: 0,
            turned: false,
        }
    }

    /// The firmware key id of encoder 0's click (0: none).
    pub fn first(&self) -> u32 {
        self.first
    }

    /// Take the firmware key id of the click of encoder 0 (`DeviceProfile::key_code(ENC1)`).
    pub fn bind(&mut self, first: u32) {
        self.first = first;
    }

    /// A key event of `view`. Returns the encoder of a click: its release, when its press came on the same view and no turn came in between.
    /// A chord (FUNC and so on) and a repeat never make a click; another key's press cancels the pending press.
    pub fn key(&mut self, view: usize, code: u32, flags: u32) -> Option<u32> {
        let enc = code.wrapping_sub(self.first);
        if self.first == 0 || enc >= ENCODERS {
            if flags & F_PRESS != 0 && flags & F_REPEAT == 0 {
                self.enc = NONE;
            }
            return None;
        }
        if flags & F_RELEASE != 0 {
            let click =
                self.enc == enc && self.view == view && !self.turned && flags & F_CHORD == 0;
            self.enc = NONE;
            return if click { Some(enc) } else { None };
        }
        if flags & F_PRESS != 0 && flags & F_REPEAT == 0 {
            self.enc = if flags & F_CHORD == 0 { enc } else { NONE };
            self.view = view;
            self.turned = false;
        }
        None
    }

    /// Forget the press that is waiting: its release is no click.
    pub fn drop_press(&mut self) {
        self.enc = NONE;
    }

    /// Whether an encoder's press is waiting for its release.
    pub fn pressed(&self) -> bool {
        self.enc != NONE
    }

    /// An encoder turn on `view`: the press that is waiting becomes a coarse step.
    pub fn turn(&mut self, view: usize) {
        if self.enc != NONE && self.view == view {
            self.turned = true;
        }
    }
}
