//! What a plan asks of the bound project, and what came of it.
use crate::current_project::*;
use crate::dkp::Ignore;
use crate::env::SlotRecord;
use crate::store_name::Path;

/// What a plan asks of the bound project; [`CurrentProject::apply`] does it.
#[derive(Clone, Copy)]
pub enum Effect {
    /// Make `slot` current from `file`, a file of the slot that passed the checks (`record` is the firmware's record of the slot). The project's file is `home` afterwards: that is
    /// `file`'s path, except for a second name, which the plan's tasks move to the first.
    BindFile {
        slot: u32,
        record: SlotRecord,
        file: SourceFile,
        home: Path,
    },
    /// Make `slot` current with an empty image; `ignored` is why a file of the slot was refused (logged and warned once).
    BindEmpty {
        slot: u32,
        record: SlotRecord,
        ignored: Option<Ignore>,
    },
    /// The current project's slot was cleared: its image is empty and its file gone.
    EmptyCurrent { slot: u32, record: SlotRecord },
    /// A stock save into `slot` is about to write: when that is not the current slot the image goes with the save. `live_stamp` is the stamp the save's fact gave the project.
    AdoptForSave { slot: u32, live_stamp: u32 },
}

/// What [`CurrentProject::apply`] came to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Applied {
    /// Done: the plan's tasks may run.
    Done,
    /// The file of a load vanished or changed between the listing and the read: the slot was bound empty and the plan ends.
    Vanished,
    /// The store refused the read of a load's file with this status (busy or not): nothing changed, the caller handles it like a refused listing.
    Refused(i32),
}
