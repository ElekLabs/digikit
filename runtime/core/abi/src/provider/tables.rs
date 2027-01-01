//! The function tables of the twelve parts, version 1 (`row::PART_*`). A table is a `repr(C)` list of `extern "C"` functions whose first argument is the instance (the
//! owner object) and, for most, the second the core. `of::<P, C>()` builds the table of an owner object with generic thunks;
//! a service file builds it in its own object, so the table has the same layout for every service and every core. A new callback is a new version of one part.
mod command;
mod describe;
mod device_knob_store;
mod dsp;
mod leave;
mod let_go;
mod lifecycle;
mod parameter_store;
mod payloads;
mod processor;
mod query;
mod records;
mod state;
mod tick;

pub use command::{CommandV1, COMMAND_NEWEST};
pub use describe::{DescribeV1, DESCRIBE_NEWEST};
pub use device_knob_store::{
    DeviceKnobCode, DeviceKnobStoreV1, DeviceKnobStoreV2, DEVICE_KNOBS_NEWEST,
};
pub use dsp::{DspV1, DSP_NEWEST};
pub use leave::{LeaveV1, LEAVE_NEWEST};
pub use let_go::{LetGoV1, LET_GO_NEWEST};
pub use lifecycle::{LifecycleV1, LIFECYCLE_NEWEST};
pub use parameter_store::{ParameterStoreV1, PARAMETERS_NEWEST};
pub use payloads::{PayloadsV1, PAYLOADS_NEWEST};
pub use processor::{ProcessorV1, PROCESSOR_NEWEST};
pub use query::{QueryV1, QUERY_NEWEST};
pub use records::{RecordsV1, RecordsV2, RECORDS_NEWEST};
pub use state::{StateV1, STATE_NEWEST};
pub use tick::{TickV1, TICK_NEWEST};
