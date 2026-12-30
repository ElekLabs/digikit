//! `Target`: what a backing resolves a call of a module to, the entry and the source that reads its windows.
use crate::pool::window_source::WindowSource;
use dkrt_sdk::sample_tracks::{Handle, PATH};

/// What a backing resolves a call of a module to: the client, the entry's handle (its frame count is the range the window may take), the NUL-terminated path of its
/// card file, the content hash of that file as the entry was loaded (0 where the source does not check it), and the source that reads it.
pub(crate) struct Target {
    pub(crate) client: usize,
    pub(crate) handle: Handle,
    pub(crate) path: [u8; PATH + 1],
    pub(crate) stamp: u32,
    pub(crate) source: WindowSource,
}
