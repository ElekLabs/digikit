//! What one pass of the DSP state machine found.

/// What one pass of `step` found: the package manager (`Rt::dsp_step`) acts on a result, then calls back `fail_done` or `loaded_done`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Advance {
    /// Nothing to settle: idle, waiting for the DSP, or a step done.
    Pending,
    /// The load in progress failed with this code. The loader takes the module down, then calls `fail_done`.
    Failed(i32),
    /// Every row of the load in progress is in. The loader lists the module, then calls `loaded_done`.
    Loaded,
}
