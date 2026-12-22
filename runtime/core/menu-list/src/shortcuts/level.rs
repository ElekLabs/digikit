//! The two levels of the page.

/// Where the user is on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// The list of modules.
    Modules,
    /// The actions of the module under the cursor of the list of modules.
    Actions,
}
