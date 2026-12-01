//! The tracing wrapper of the seams: [`TracedSeam`] holds a seam and a [`Trace`], and each call through it is announced with `Begin` before and `End` (with the status it
//! answered) after. The manager is built over wrapped seams and is unchanged; with [`NoTrace`](crate::NoTrace) every wrapper asks `on` once and calls straight through.
//!
//! - `memory`, `linker`, `code`, `installer`: the impl of each seam trait for `TracedSeam`.

use crate::{PackageId, Phase, Step, Trace};

mod code;
mod installer;
mod linker;
mod memory;

/// A seam `S` whose calls are traced to `T`.
pub struct TracedSeam<S, T> {
    inner: S,
    trace: T,
}

impl<S, T: Trace> TracedSeam<S, T> {
    pub fn new(inner: S, trace: T) -> Self {
        TracedSeam { inner, trace }
    }

    /// Runs `call`, with its begin before and its end after when the trace is on. `status` reads the answer's status.
    fn run<R>(
        &mut self,
        step: Step,
        package: PackageId,
        call: impl FnOnce(&mut S) -> R,
        status: impl FnOnce(&R) -> i32,
    ) -> R {
        if !self.trace.on() {
            return call(&mut self.inner);
        }
        let name = self.trace.name_of(package);
        self.trace.event(Phase::Begin, step, package, name, 0);
        let r = call(&mut self.inner);
        self.trace
            .event(Phase::End, step, package, name, status(&r));
        r
    }
}

#[cfg(test)]
mod tests;
