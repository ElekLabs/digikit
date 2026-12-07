//! The engine's refusals as RPC errors, and back for the results the plumbing hands the engine.

use super::*;
use crate::engine::ErrorKind;

impl From<EngineError> for RpcError {
    fn from(error: EngineError) -> Self {
        let code = match error.kind {
            ErrorKind::NoFirmware => code::NO_FIRMWARE,
            ErrorKind::BadParams => code::BAD_PARAMS,
            ErrorKind::Busy => code::BUSY,
            ErrorKind::StaleSession => code::STALE_SESSION,
            ErrorKind::FirmwareRejected => code::FIRMWARE_REJECTED,
            ErrorKind::AudioUnavailable => code::AUDIO_UNAVAILABLE,
            ErrorKind::GuestFault => code::GUEST_FAULT,
            ErrorKind::Io => code::IO,
            ErrorKind::Timeout => code::TIMEOUT,
            ErrorKind::Cancelled => code::CANCELLED,
            ErrorKind::Other(other) => other,
        };
        let mut rpc = RpcError::new(code, error.message);
        rpc.data = error.data;
        rpc
    }
}

impl From<RpcError> for EngineError {
    fn from(error: RpcError) -> Self {
        let kind = match error.code {
            code::NO_FIRMWARE => ErrorKind::NoFirmware,
            code::BAD_PARAMS => ErrorKind::BadParams,
            code::BUSY => ErrorKind::Busy,
            code::STALE_SESSION => ErrorKind::StaleSession,
            code::FIRMWARE_REJECTED => ErrorKind::FirmwareRejected,
            code::AUDIO_UNAVAILABLE => ErrorKind::AudioUnavailable,
            code::GUEST_FAULT => ErrorKind::GuestFault,
            code::IO => ErrorKind::Io,
            code::TIMEOUT => ErrorKind::Timeout,
            code::CANCELLED => ErrorKind::Cancelled,
            other => ErrorKind::Other(other),
        };
        let mut engine = EngineError::new(kind, error.message);
        engine.data = error.data;
        engine
    }
}

/// The refusal for a request that needs a runtime when none is loaded.
pub(super) fn no_firmware<T>() -> Result<T, RpcError> {
    Err(RpcError::no_firmware())
}
