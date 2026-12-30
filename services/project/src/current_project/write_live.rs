//! `WriteLive`: what the write of the live image is for.
use crate::env::SlotRecord;
use crate::store_name::Path;

/// The write of the live image as `to` for slot `slot` with the record `record` (the firmware's name and stamp) and write counter `counter`. The current project freezes its image for
/// it (`freeze_into`) and is marked written when it ended well (`mark_written`). The job then removes the first `superseded_count` of `superseded` (the copies this write
/// supersedes), in the same job: a removal that fails leaves the project unsaved, and the next save writes it again and removes the old copies.
#[derive(Clone, Copy)]
pub struct WriteLive {
    pub to: Path,
    pub slot: u8,
    pub record: SlotRecord,
    pub counter: u32,
    pub superseded: [Path; 3],
    pub superseded_count: u8,
}
