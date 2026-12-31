//! The optional part of a service that owns knobs of the device itself (the part `DeviceKnobStore` of `service!`). The parameter directory of the system package asks it
//! for an id whose module part is `DEVICE_KNOBS`, and reads and writes the value itself by the row the service names. The methods run in the UI task.
use super::Status;
use crate::core_api::CoreApi;
use crate::parameter::{ParameterInfo, RowCode, Track};

/// What a service that owns device knobs offers.
pub trait DeviceKnobStore<C: CoreApi>: Sized {
    /// The item number of the knob after `after` (`None`: the first), of all tracks. `E_NOT_FOUND` after the last.
    fn next(&mut self, core: &C, after: Option<u32>) -> Result<u32, Status>;

    /// The knob `item`: its facts into `info`, and the firmware's number of its row. `E_NOT_FOUND` when there is no such knob, or `track` (one the gate
    /// admitted) has it not now; `None`: of any track. `E_SET_NO_PROJECT` when the answer needs the track and there is no project.
    fn knob(
        &mut self,
        core: &C,
        item: u32,
        track: Option<Track>,
        info: &mut ParameterInfo,
    ) -> Result<RowCode, Status>;
}
