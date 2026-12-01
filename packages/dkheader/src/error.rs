//! Why a file has no needs.

/// Why a file has no needs: the loader would refuse it (or the source could not be read).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// the source could not be read
    Unreadable,
    /// not a `.dkm` of this format, or its size fields do not match the file
    Header,
    /// the sizes of the image, bss or a table do not fit the file
    Sizes,
    /// the `register` table is malformed
    Register,
    /// the DSP section is malformed
    Dsp,
    /// The optional ColdFire peer voice is malformed.
    PeerVoice,
}

impl Error {
    /// A short text for a log or a tool.
    pub fn text(self) -> &'static str {
        if self == Error::Unreadable {
            "the file cannot be read"
        } else if self == Error::Header {
            "not a .dkm of this format"
        } else if self == Error::Sizes {
            "the sizes of the image or a table do not fit the file"
        } else if self == Error::Register {
            "the register table is malformed"
        } else if self == Error::PeerVoice {
            "the peer voice section is malformed or uses an unsupported ABI"
        } else {
            "the DSP section is malformed"
        }
    }
}
