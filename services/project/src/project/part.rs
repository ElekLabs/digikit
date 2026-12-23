//! `ProjectService` and its record part: the calls of the part's exports, and the calls the service makes to it.
use super::{Host, ProjectService};
use crate::dkp::Refused;
use crate::record_part::PartCall;
use dkrt_abi::module_callback::ModuleCallback;
use dkrt_sdk::proto::{E_SET_FULL, E_SET_OFF};
use dkrt_sdk::{logk, E_NOT_FOUND, E_RANGE};

impl<H: Host> ProjectService<H> {
    /// `dk_project_part_register`: the part `tag` of the calling service, with its reserve and callback. See `RecordPart::register`; a project that is current installs for it once.
    pub fn part_register(&mut self, tag: u8, reserve: u32, callback: ModuleCallback) -> i32 {
        self.part.register(
            tag,
            reserve,
            callback,
            self.current.epoch(),
            self.current.is_bound(),
        )
    }

    /// `dk_project_part_bytes`: the part's bytes in the live image.
    pub fn part_bytes(&self, tag: u8) -> Result<&[u8], i32> {
        if !self.part.holds(tag) {
            return Err(E_NOT_FOUND);
        }
        self.current.part_bytes(tag).map_err(status_of)
    }

    /// `dk_project_part_splice`: the window of the part's bytes after the replacement. A refusal because the image is full logs one `PROJECT_PART_FULL` and answers `E_SET_FULL`; the image
    /// is as it was.
    pub fn part_splice(
        &mut self,
        tag: u8,
        at: usize,
        remove: usize,
        insert: usize,
    ) -> Result<&mut [u8], i32> {
        if !self.part.holds(tag) {
            return Err(E_NOT_FOUND);
        }
        let slot = self.current.slot().as_i32() as u32;
        let result = self.current.part_splice(tag, at, remove, insert);
        if let Err(Refused::Full { wanted, free }) = result {
            self.host.log(
                logk::PROJECT_PART_FULL,
                [slot, tag as u32, wanted as u32, free as u32, 0],
            );
        }
        result.map_err(status_of)
    }

    /// The next call due to the part (the file fires it outside the owner's borrow, then tells `part_fired`).
    pub fn take_part_call(&mut self) -> Option<PartCall> {
        self.part.take_call()
    }

    /// The call ended with `status`: a part whose module is gone is forgotten (with its reserve).
    pub fn part_fired(&mut self, call: &PartCall, status: i32) {
        self.part.fired(call, status);
    }
}

fn status_of(refused: Refused) -> i32 {
    match refused {
        Refused::Full { .. } => E_SET_FULL,
        Refused::Range => E_RANGE,
        Refused::Off => E_SET_OFF,
    }
}
