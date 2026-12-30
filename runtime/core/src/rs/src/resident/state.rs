//! `StateFns`: the resident state. Each entry is the owner's function behind a C signature.
use dkrt_abi::resident::{Group, StateFns};

pub(super) static FNS: Group<StateFns> = Group::new(StateFns {
    init_once: crate::state::init_once,
    on_other_task,
});

unsafe extern "C" fn on_other_task() -> u32 {
    crate::resident_query::on_other_task().into()
}
