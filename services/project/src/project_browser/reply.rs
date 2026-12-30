//! What a call of the Project Manager answers: the status for the caller, and the slot whose file the root must queue a read for (the browser owns no queue).

/// The answer of `get`, `modules`, `settings` or `read`.
pub struct Reply {
    status: i32,
    ask: Option<u32>,
}

impl Reply {
    /// The call is answered with `status`; nothing is asked for.
    pub fn status(status: i32) -> Reply {
        Reply { status, ask: None }
    }

    /// The call answers `E_AGAIN` and the file of `slot` must be read.
    pub fn ask(slot: u32) -> Reply {
        Reply {
            status: dkrt_sdk::proto::E_AGAIN,
            ask: Some(slot),
        }
    }

    /// The slot to read the file of, if the call asked for one.
    pub fn asked(&self) -> Option<u32> {
        self.ask
    }

    /// The status for the caller.
    pub fn code(&self) -> i32 {
        self.status
    }
}
