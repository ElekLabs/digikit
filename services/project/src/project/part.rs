//! `ProjectService` and its record part: the calls of the part's exports, and the calls the service makes to it.
use super::{Host, ProjectService};
use crate::dkp::{Ignore, Refused};
use crate::record_part::PartCall;
use dkrt_abi::module_callback::ModuleCallback;
use dkrt_sdk::proto::{E_SET_FULL, E_SET_OFF};
use dkrt_sdk::{logk, E_NOT_FOUND, E_RANGE, OK};

impl<H: Host> ProjectService<H> {
    /// `dk_project_part_register`: the part `tag` of the calling service, with its callback. See `RecordPart::register`; a project that is current installs for it once.
    pub fn part_register(&mut self, tag: u8, callback: ModuleCallback) -> i32 {
        self.part
            .register(tag, callback, self.current.epoch(), self.current.is_bound())
    }

    /// `dk_project_part_reserve`: the bytes the part keeps free. It makes no call due.
    pub fn part_reserve(&mut self, tag: u8, bytes: u32) -> i32 {
        self.part.reserve(tag, bytes)
    }

    /// `dk_project_part_bytes`: the part's bytes in the live image.
    pub fn part_bytes(&self, tag: u8) -> Result<&[u8], i32> {
        if !self.part.holds(tag) {
            return Err(E_NOT_FOUND);
        }
        self.current.part_bytes(tag).map_err(status_of)
    }

    /// `dk_project_part_splice`: the window of the part's bytes after the replacement. A refusal because the image is full answers `E_SET_FULL` and logs nothing (the part's owner tells the user); the image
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
        self.current
            .part_splice(tag, at, remove, insert)
            .map_err(status_of)
    }

    /// The next call due to the part (the file fires it outside the owner's borrow, then tells `part_fired`).
    pub fn take_part_call(&mut self) -> Option<PartCall> {
        self.part.take_call()
    }

    /// The call ended with `status`: a part whose module is gone is forgotten (with its reserve).
    pub fn part_fired(&mut self, call: &PartCall, status: i32) {
        if !self.part.fired(call, status) && status != OK && status != E_NOT_FOUND {
            self.host.log(
                logk::PROJECT_IGNORED,
                [call.event(), Ignore::PartFailed as u32, status as u32, 0, 0],
            );
        }
    }
}

fn status_of(refused: Refused) -> i32 {
    match refused {
        Refused::Full => E_SET_FULL,
        Refused::Range => E_RANGE,
        Refused::Off => E_SET_OFF,
    }
}
