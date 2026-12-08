//! What answers the DSP side of a session that `AudioOptions` asks for.

use crate::Kind;

/// The DSP side of a session: the SHARC+ engine, zeros, or the link responder. The last two have no engine and produce no
/// PCM; they are restored from the ColdFire ready snapshot (`snapshot`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DspMode {
    #[default]
    Sharc,
    /// The DSPI2 peer answers zeros.
    Zero,
    /// The link responder answers as a healthy DSP that runs no code (`periph::link_peer`), so the code channel is
    /// acknowledged. Needs the device's code-channel geometry and the image's patch record, which a patched load supplies.
    Link,
}

impl DspMode {
    /// A stand-in for the DSP: no engine, no PCM.
    pub fn without_engine(self) -> bool {
        self != Self::Sharc
    }

    /// The companion kind that answers for this mode.
    pub fn kind(self) -> Kind {
        match self {
            Self::Sharc => Kind::Sharc,
            Self::Zero => Kind::Zero,
            Self::Link => Kind::Link,
        }
    }

    /// The suffix of the ColdFire ready state cached for this mode: each stand-in answers the guest differently.
    pub fn snapshot_suffix(self) -> &'static str {
        match self {
            Self::Sharc => "",
            Self::Zero => "-zero",
            Self::Link => "-link",
        }
    }
}
