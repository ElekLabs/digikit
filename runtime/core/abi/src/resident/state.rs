//! `StateFns`: the resident state (`state.rs`).

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StateFns {
    /// First-use setup of the runtime (the arena's free list, the magic): once per boot.
    pub init_once: unsafe extern "C" fn(),
    /// 1 when the caller is known to run in another task than the UI task (`resident_query::on_other_task`), else 0. What only the UI task may touch is refused then.
    pub on_other_task: unsafe extern "C" fn() -> u32,
}
