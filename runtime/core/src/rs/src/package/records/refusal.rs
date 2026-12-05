//! What a refused module left for the boot's report: the load status of the refusal, the rule of the core that refused it (a refused admission) and the name of the module that was
//! missing (a refused import). Kept by the image-less record of a module that did not load (`RecordBlock::imageless`), so the slot's story outlives the load that failed.

use dkrt_abi::plan::Reason;
use dkrt_sdk::NEEDS_LEN;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Refusal {
    code: i32,
    reason: Option<Reason>,
    missing: [u8; NEEDS_LEN],
}

// The ColdFire size is the number the tests and host tools count the image-less block with (`RECORD_BYTES` + this); the host's types are wider.
#[cfg(target_pointer_width = "32")]
const _: () = assert!(core::mem::size_of::<Refusal>() == dkheader::RECORD_REFUSAL_BYTES as usize);

impl Refusal {
    /// Nothing was left: no code, no rule, no missing module.
    pub(crate) const NONE: Refusal = Refusal {
        code: 0,
        reason: None,
        missing: [0; NEEDS_LEN],
    };

    pub(crate) const fn new(code: i32, reason: Option<Reason>, missing: [u8; NEEDS_LEN]) -> Self {
        Refusal {
            code,
            reason,
            missing,
        }
    }

    /// The same detail with the rule of the core that refused admission.
    pub(crate) const fn with_reason(self, reason: Option<Reason>) -> Self {
        Refusal { reason, ..self }
    }

    /// The same detail with the name of the module that a refused import needed.
    pub(crate) const fn with_missing(self, missing: [u8; NEEDS_LEN]) -> Self {
        Refusal { missing, ..self }
    }

    /// The same detail with the load status of the refusal.
    pub(crate) const fn with_code(self, code: i32) -> Self {
        Refusal { code, ..self }
    }

    /// The load status of the refusal (0: not set yet).
    pub(crate) const fn code(&self) -> i32 {
        self.code
    }

    /// The rule of the core that refused admission (`None`: admission did not refuse).
    pub(crate) const fn reason(&self) -> Option<Reason> {
        self.reason
    }

    /// The name of the module that a refused import needed (NUL padded; empty: none).
    pub(crate) const fn missing(&self) -> [u8; NEEDS_LEN] {
        self.missing
    }
}
