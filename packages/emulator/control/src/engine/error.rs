//! What the engine refuses with: a kind the plumbing maps to its own error codes, and a message.

use serde_json::Value;

/// Why the engine refused or failed. `Other` carries a plumbing code the engine passes through (a job finished by plumbing code).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ErrorKind {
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
pub(crate) struct EngineError {
    pub(crate) kind: ErrorKind,
    pub(crate) message: String,
    pub(crate) data: Option<Value>,
}

pub(crate) type EngineResult<T = Value> = Result<T, EngineError>;

impl EngineError {
    pub(crate) fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            data: None,
        }
    }
    pub(crate) fn bad_params(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::BadParams, message)
    }
    pub(crate) fn no_firmware() -> Self {
        Self::new(ErrorKind::NoFirmware, "No firmware selected")
    }
    pub(crate) fn rejected(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::FirmwareRejected, message)
    }
    pub(crate) fn io(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Io, message)
    }
    pub(in crate::engine) fn guest_fault(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::GuestFault, message)
    }
}
