/// Why a call of the sample viewport's C calls refused (`viewport_abi`): the cause is the negative status the call answers and the `cause` argument of the runtime's `VIEWPORT_REFUSED` event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewportFault {
    /// A null pointer (the state, the input or the output).
    Null = 1,
    /// The state was never given to `dk_sample_viewport_init` (its size word is not this layout's, or its version is 0).
    Uninitialised = 2,
    /// The state was initialised by a newer layout than this runtime knows.
    NewerVersion = 3,
}

impl ViewportFault {
    /// The cause number: 1, 2 or 3.
    pub const fn cause(self) -> u32 {
        self as u32
    }

    /// The status a C call answers for this fault: `-cause`.
    pub const fn status(self) -> i32 {
        -(self as i32)
    }

    /// The fault a status stands for (the inverse of `status`); `None` for 0 and for a positive or unknown status.
    pub const fn of_status(status: i32) -> Option<ViewportFault> {
        if status == ViewportFault::Null.status() {
            Some(ViewportFault::Null)
        } else if status == ViewportFault::Uninitialised.status() {
            Some(ViewportFault::Uninitialised)
        } else if status == ViewportFault::NewerVersion.status() {
            Some(ViewportFault::NewerVersion)
        } else {
            None
        }
    }
}

/// Which causes have been said: a page that asks at every draw says each cause once (the playhead's rule, `Playhead::first_refusal`).
#[derive(Clone, Copy, Debug, Default)]
pub struct ViewportFaults {
    said: u32,
}

impl ViewportFaults {
    /// Nothing said yet.
    pub const fn new() -> ViewportFaults {
        ViewportFaults { said: 0 }
    }

    /// Is this the first time of `fault`'s cause? Records it.
    pub fn first(&mut self, fault: ViewportFault) -> bool {
        let bit = 1 << fault.cause();
        let news = self.said & bit == 0;
        self.said |= bit;
        news
    }
}

#[cfg(test)]
mod tests;
