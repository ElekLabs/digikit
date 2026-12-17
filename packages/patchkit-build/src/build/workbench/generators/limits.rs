//! The limits of a generator's declaration, in one place. patchkit refuses a `generator.toml` that exceeds them (the error names the file and the entry),
//! `generator_limits.h` (`c_limits`) gives the same numbers to the module's C, and the module's `workbench/*.proto` must carry them: the query handlers
//! check that at build time and cut nothing.

/// The longest name of a generator or a parameter: it is part of the C names around it.
pub(super) const NAME_MAX_BYTES: usize = 24;
/// The longest label of a generator, a parameter or a choice.
pub(super) const LABEL_MAX_BYTES: usize = 24;
/// The longest description of a generator: one line of the device page.
pub(super) const DESCRIPTION_MAX_BYTES: usize = 96;
/// The most choices of one parameter.
pub(super) const CHOICES_MAX: usize = 16;
/// The most parameters of a generator: the table passes the values as an array of this many numbers.
pub(super) const PARAMS_MAX: usize = 4;
