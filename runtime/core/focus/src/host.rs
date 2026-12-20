/// What the glue needs from the world: passed in, so the decisions run over fakes.
pub trait Host {
    /// The block clock reading (`dk_time_blocks`, 1500 a second): each knob motion settles from the difference of two readings.
    fn now(&self) -> u32;
    /// The digikit id of the device, which picks the feel table of the stock roles.
    fn device(&self) -> u32;
    /// A call was refused: `what` names the refusal (at most 16 bytes are logged) and `value` is its detail (a cell index, a size). The call changes nothing.
    fn refused(&self, what: &'static str, value: u32);
}
