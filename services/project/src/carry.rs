//! The bytes a reload carries: [`CarryOut`] writes them and [`CarryIn`] reads them (all integers big-endian, a deadline as the time left). Each owner of state writes and reads its own
//! fields with these; the layout of the whole and its version are in `project_service/carry.rs`.
mod deadline;
mod reader;
mod writer;

use deadline::DEADLINE_MAX_MS;
pub(crate) use reader::CarryIn;
pub(crate) use writer::CarryOut;
