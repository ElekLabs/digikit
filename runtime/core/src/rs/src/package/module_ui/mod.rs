//! The Workbench settings registered by loaded content modules. MIDI submits bounded work and reads completions.
//! Only the UI task accesses the real module settings. The shared queue is touched with interrupts masked.

mod call;
mod completion;
mod cursor;
mod descriptor;
mod enrollment;
mod job;
mod kind;
mod query_table;
mod registry;
mod request;
mod tick;

pub(crate) use self::enrollment::{format_part, PART};
#[cfg(test)]
pub(crate) use self::query_table::{QUERIES_MAX, WIRE_ENTRY_SIZE, WIRE_METHOD_OFFSET};
pub(crate) use self::registry::{
    command, dk_workbench_register, dk_workbench_register_queries, instance, publish,
    scope_changed, set_boot_sequence, setting_changed, withdraw,
};
#[cfg(test)]
pub(crate) use self::registry::{query_count, stand_in_queries};
pub(crate) use self::tick::tick;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod vectors;
