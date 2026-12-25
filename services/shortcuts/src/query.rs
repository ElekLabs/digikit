//! `shortcuts` service, the `Query` part (docs/plans/extensibility.md, section 7). Reads only; the changes are the `Command` part (`command`).
//!
//! - `Q_LIST` ([`list`]): every action of every loaded module, bound or not, with the keys it has and what is wrong with them.
//! - `Q_REVISION`: the revision of that list ([`Shortcuts::revision`]).
//! - `Q_CAPTURE` ([`capture`]): where the capture stands and the chord it took, with the checks the service can make on it.
mod capture;
mod list;

pub use capture::{
    CaptureReply, CAPTURE_CLASHED_ACTION, CAPTURE_CLASH_OWNER, CAPTURE_FLAGS,
    CAPTURE_FLAG_INACTIVE, CAPTURE_HOLD, CAPTURE_OWNER, CAPTURE_PHASE, CAPTURE_PRESS_COUNT,
    CAPTURE_PRESS_FIRST, CAPTURE_REPLY_BYTES, CAPTURE_SOURCE, CAPTURE_TARGET_ACTION,
};
pub use list::{
    ACTION_ID, ACTION_KIND, ACTION_LABEL, ACTION_SCOPE, BODY_BYTES, FLAGS, FLAG_BOUND,
    FLAG_CLASHED, FLAG_INACTIVE, FLAG_NO_ROOM, FLAG_SHADOWS, HOLD, KEEPER_ACTION, KEEPER_OWNER,
    LAYER, LIST_KIND_ACTION, PRESS_COUNT, PRESS_FIRST,
};

use crate::shortcuts::Shortcuts;
use crate::subscription::KeyRoutine;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::query_list::Q_LIST;
use dkrt_abi::provider::{Query, Status};
use dkrt_sdk::{E_NOT_FOUND, E_TOO_BIG};

use dkrt_abi::provider::shortcuts_wire::REVISION_REPLY_BYTES;
pub use dkrt_abi::provider::shortcuts_wire::{Q_CAPTURE, Q_REVISION};

impl<C: CoreApi, R: KeyRoutine> Query<C> for Shortcuts<R> {
    fn query(&self, core: &C, op: u32, req: &[u8], reply: &mut [u8]) -> Result<usize, Status> {
        match op {
            Q_LIST => list::list(core, self, req, reply),
            Q_REVISION => {
                let out = reply.get_mut(..REVISION_REPLY_BYTES).ok_or(E_TOO_BIG)?;
                out.copy_from_slice(&self.revision().to_be_bytes());
                Ok(REVISION_REPLY_BYTES)
            }
            Q_CAPTURE => capture::report(self, core, reply),
            _ => Err(E_NOT_FOUND),
        }
    }
}
