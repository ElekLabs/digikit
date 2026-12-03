//! Counters of the running runtime that exist only in some builds (frames, DSP halt, sink underruns).

use super::*;

#[cfg(feature = "sharc")]
pub(super) fn frames(runtime: &Runtime) -> u64 {
    runtime.frames_sent()
}

#[cfg(not(feature = "sharc"))]
pub(super) fn frames(_runtime: &Runtime) -> u64 {
    0
}

#[cfg(feature = "sharc")]
pub(super) fn dsp_halted(runtime: &Runtime) -> Option<String> {
    runtime.dsp_halted()
}

#[cfg(not(feature = "sharc"))]
pub(super) fn dsp_halted(_runtime: &Runtime) -> Option<String> {
    None
}

#[cfg(feature = "sharc")]
pub(super) fn sink_underruns(runtime: &Runtime) -> Option<u64> {
    runtime.sink_underruns()
}

#[cfg(not(feature = "sharc"))]
pub(super) fn sink_underruns(_runtime: &Runtime) -> Option<u64> {
    None
}
