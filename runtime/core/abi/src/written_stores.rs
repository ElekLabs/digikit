//! [`WrittenStores`]: which stores a saved change wrote, as the change reports it. A change that wrote the project's store lasts only once the project is saved.

use crate::settings_scope::Scope;

/// The stores one change wrote; none when it found everything as asked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WrittenStores {
    project: bool,
    device: bool,
}

impl WrittenStores {
    pub const NONE: WrittenStores = WrittenStores {
        project: false,
        device: false,
    };

    /// The store of `scope` alone.
    pub fn of(scope: Scope) -> WrittenStores {
        let project = scope == Scope::Project;
        WrittenStores {
            project,
            device: !project,
        }
    }

    /// The stores of both.
    pub fn and(self, other: WrittenStores) -> WrittenStores {
        WrittenStores {
            project: self.project || other.project,
            device: self.device || other.device,
        }
    }

    /// The stores as bits, each the code of its scope (`DK_BINDINGS_PROJECT` is 1, `DK_BINDINGS_DEVICE` is 2).
    pub const fn bits(self) -> u32 {
        (if self.project {
            Scope::Project.code()
        } else {
            0
        }) | (if self.device { Scope::Device.code() } else { 0 })
    }

    pub fn has(self, scope: Scope) -> bool {
        if scope == Scope::Project {
            self.project
        } else {
            self.device
        }
    }
}
