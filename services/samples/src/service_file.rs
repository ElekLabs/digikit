//! `ServiceFile`: what the owner asks of the service file it is linked into: the peak windows' job cells and end routine, and the sound
//! memory the file has.
use crate::peak_windows::job_link::JobLink;
use crate::pool::file_storage::FileStorage;
use dkrt_abi::core_api::CoreApi;

pub trait ServiceFile {
    /// The pool over sound memory of this file (`NoMemory` for a file without one).
    type Memory: FileStorage;

    fn job_link() -> JobLink;

    /// The pool over the sound memory of this image; `None` when the file has none, or the image lacks the flashed part it needs.
    fn memory<C: CoreApi>(core: &C) -> Option<Self::Memory>;
}
