//! Why a settings call did nothing. A refusal changes no state.
use dkrt_sdk::proto::{E_SET_NO_PROJECT, E_SET_SCOPE};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A project write with no project to hold it (no project layer, or the layer has nothing to hold now). The write never falls back to the device.
    NoProject,
    /// The scope or the owner cannot do this: no scope, a service in the project scope, or a device-scope remove that needs the Phase 5 flash.
    Scope,
    /// The store's own answer, as it is (`E_SET_KEY`, `E_SET_VALUE`, `E_SET_FULL`, `E_SET_NOKEY`, `E_SET_OFF`, or a refusal the project layer passes through).
    Store(i32),
}

impl Refusal {
    /// The status a caller outside the runtime gets.
    pub const fn status(self) -> i32 {
        match self {
            Refusal::NoProject => E_SET_NO_PROJECT,
            Refusal::Scope => E_SET_SCOPE,
            Refusal::Store(status) => status,
        }
    }

    /// 0 or more is success, a negative status a refusal.
    pub const fn of_status(status: i32) -> Result<u32, Refusal> {
        if status >= 0 {
            Ok(status as u32)
        } else {
            Err(match status {
                E_SET_NO_PROJECT => Refusal::NoProject,
                E_SET_SCOPE => Refusal::Scope,
                other => Refusal::Store(other),
            })
        }
    }

    /// The status of a call: its length or 0, or the refusal's.
    pub const fn status_of(result: Result<u32, Refusal>) -> i32 {
        match result {
            Ok(n) => n as i32,
            Err(refusal) => refusal.status(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dkrt_sdk::proto::E_SET_FULL;

    #[test]
    fn a_status_and_its_refusal_map_both_ways() {
        for r in [
            Refusal::NoProject,
            Refusal::Scope,
            Refusal::Store(E_SET_FULL),
        ] {
            assert_eq!(Refusal::of_status(r.status()), Err(r));
        }
        assert_eq!(Refusal::of_status(0), Ok(0));
        assert_eq!(Refusal::of_status(7), Ok(7));
        assert_eq!(Refusal::status_of(Ok(7)), 7);
    }
}
