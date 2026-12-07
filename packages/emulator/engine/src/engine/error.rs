//! What the engine refuses with: a kind the plumbing maps to its own error codes, and a message.

use serde_json::Value;

/// Why the engine refused or failed. `Other` carries a plumbing code the engine passes through (a job finished by plumbing code).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    NoFirmware,
    BadParams,
    Busy,
    /// The request names a session, card or epoch that is no longer the current one.
    StaleSession,
    FirmwareRejected,
    AudioUnavailable,
    GuestFault,
    Io,
    Timeout,
    Cancelled,
    Other(i64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct EngineError {
    pub kind: ErrorKind,
    pub message: String,
    pub data: Option<Value>,
}

pub type EngineResult<T = Value> = Result<T, EngineError>;

impl EngineError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            data: None,
        }
    }
    pub fn bad_params(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::BadParams, message)
    }
    pub fn no_firmware() -> Self {
        Self::new(ErrorKind::NoFirmware, "No firmware selected")
    }
    pub fn rejected(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::FirmwareRejected, message)
    }
    pub fn io(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Io, message)
    }
    pub(in crate::engine) fn guest_fault(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::GuestFault, message)
    }
}
