//! `JobLink`: what the service file gives the peak windows at its start, and `JobFile`: the trait it gives it through.

use crate::peak_windows::PeakJobs;
use dkrt_sdk::api::JobDoneFn;

/// The cells of the jobs and the routine the runtime calls when a job ends. Both are the file's: the cells are a static outside the owner, and the routine posts the end to the file's owner.
#[derive(Clone, Copy)]
pub struct JobLink {
    cells: &'static PeakJobs,
    done: JobDoneFn,
}

impl JobLink {
    pub const fn new(cells: &'static PeakJobs, done: JobDoneFn) -> Self {
        JobLink { cells, done }
    }

    pub(crate) const fn cells(&self) -> &'static PeakJobs {
        self.cells
    }

    pub(crate) const fn done(&self) -> JobDoneFn {
        self.done
    }
}

/// The service file, as the owner knows it at its start.
pub trait JobFile {
    fn job_link() -> JobLink;
}
