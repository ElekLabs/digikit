//! `ServiceFile`: what the owner asks of the service file it is linked into: the peak windows' job cells and end routine, and the backing
//! adapter.
use crate::peak_windows::job_link::JobLink;
use crate::pool::Pool;
use dkrt_abi::core_api::CoreApi;

pub trait ServiceFile {
    fn job_link() -> JobLink;

    /// The backing adapter of this image. Asked at the start and on each pass, so it must answer the same each time. The default is the
    /// adapter the image has in `sample_pool_info`; a file with a backing of its own gives that one.
    fn adapter<C: CoreApi>(core: &C) -> Pool {
        // SAFETY: the table of the image holds the addresses of the adapter's functions
        unsafe { Pool::from_info(core) }
    }
}
