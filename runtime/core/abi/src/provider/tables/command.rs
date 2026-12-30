use crate::core_api::CoreApi;
use crate::provider::Command;
use crate::provider::{Enter, Plain};
use core::ffi::c_void;
use dkrt_sdk::E_BUSY;

/// The newest version of the command part the core knows.
pub const COMMAND_NEWEST: u16 = 1;

/// The command part, version 1 (tag `PART_COMMAND`): the call of the resident command entry, shaped as the query part's (the instance and the core first; the core as in the tick
/// part: a pointer to the `CoreApi` value the service file uses). The result is the length of the reply or a negative status.
#[repr(C)]
pub struct CommandV1 {
    pub command:
        unsafe extern "C" fn(*mut c_void, *const c_void, u32, *const u8, u32, *mut u8, u32) -> i32,
}

// A table is immutable static data.
unsafe impl Sync for CommandV1 {}

impl CommandV1 {
    /// The table of owner object `P`.
    pub const fn of<P: Command<C>, C: CoreApi>() -> CommandV1 {
        Self::of_in::<P, C, Plain>()
    }

    /// As `of`, with the way a function reaches the instance: `G` (`Enter`; the service file's own `service!` gives the owner's guard).
    pub const fn of_in<P: Command<C>, C: CoreApi, G: Enter<P>>() -> CommandV1 {
        CommandV1 {
            command: command::<P, C, G>,
        }
    }
}

unsafe extern "C" fn command<P: Command<C>, C: CoreApi, G: Enter<P>>(
    inst: *mut c_void,
    core: *const c_void,
    op: u32,
    req: *const u8,
    req_len: u32,
    reply: *mut u8,
    reply_len: u32,
) -> i32 {
    let req = if req_len == 0 {
        &[][..]
    } else {
        core::slice::from_raw_parts(req, req_len as usize)
    };
    let reply = if reply_len == 0 {
        &mut [][..]
    } else {
        core::slice::from_raw_parts_mut(reply, reply_len as usize)
    };
    match G::enter(inst, Err(E_BUSY), |p: &mut P| {
        p.command(&*(core as *const C), op, req, reply)
    }) {
        Ok(len) => len as i32,
        Err(status) => status,
    }
}
