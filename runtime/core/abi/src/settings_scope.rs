//! Where a setting is kept: in the current project, or on the device for every project.
use crate::settings_refusal::Refusal;
use dkrt_sdk::proto::E_SET_SCOPE;

/// The two places a setting lives. The codes are the ones a call from outside the runtime names; 0 is no scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// The current project's file. Without a project, a write is refused (`Refusal::NoProject`).
    Project = 1,
    /// The settings record on the card, the same for every project.
    Device = 2,
}

impl Scope {
    /// The scope of a code; 0 and any other code is refused (`Refusal::Scope`).
    pub const fn from_code(code: u32) -> Result<Scope, Refusal> {
        match code {
            1 => Ok(Scope::Project),
            2 => Ok(Scope::Device),
            _ => Err(Refusal::Scope),
        }
    }

    pub const fn code(self) -> u32 {
        self as u32
    }
}

const _: () = assert!(Refusal::Scope.status() == E_SET_SCOPE);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_names_one_scope_and_zero_names_none() {
        assert_eq!(Scope::from_code(1), Ok(Scope::Project));
        assert_eq!(Scope::from_code(2), Ok(Scope::Device));
        assert_eq!(Scope::from_code(0), Err(Refusal::Scope));
        assert_eq!(Scope::from_code(3), Err(Refusal::Scope));
        assert_eq!(Scope::Device.code(), 2);
    }
}
