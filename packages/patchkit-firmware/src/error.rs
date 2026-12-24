use std::fmt;

#[macro_export]
macro_rules! err {
    ($($t:tt)*) => { $crate::error::Error(format!($($t)*)) };
}

/// Every failure patchkit reports is a message for a person; there is nothing to match on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub String);

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Error {}

impl From<dt2_firmware_loader::Error> for Error {
    fn from(e: dt2_firmware_loader::Error) -> Self {
        Error(format!("firmware container: {e}"))
    }
}
impl From<dkports::Error> for Error {
    fn from(e: dkports::Error) -> Self {
        Error(e.0)
    }
}
impl From<dkpatchrecord::Error> for Error {
    fn from(e: dkpatchrecord::Error) -> Self {
        Error(e.0)
    }
}
impl From<String> for Error {
    fn from(e: String) -> Self {
        Error(e)
    }
}
impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error(format!("json: {e}"))
    }
}
impl From<toml::de::Error> for Error {
    fn from(e: toml::de::Error) -> Self {
        Error(format!("toml: {e}"))
    }
}

pub use dkpatchrecord::error::hex;

pub fn unhex(s: &str) -> Result<Vec<u8>> {
    Ok(dkpatchrecord::error::unhex(s)?)
}

pub fn sha256_hex(b: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex(&Sha256::digest(b))
}
