/// The tasks that read a table's rows while the UI task writes them (the `CTX_*` classes of the hook contexts). The class decides when a vacated row is idle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Readers(u8);

impl Readers {
    /// A task below the UI task: a preempted read may hold a row pointer, so a vacated row is idle only when every parked task is parked.
    pub const TASK: u8 = 1;
    /// The UI task: the writer runs in it, so no read is in progress.
    pub const UI: u8 = 2;
    /// A task above the UI task.
    pub const ABOVE_UI: u8 = 4;
    /// An interrupt handler.
    pub const IRQ: u8 = 8;

    /// The classes of `bits`; `None` for none or an unknown bit.
    pub fn from_bits(bits: u8) -> Option<Readers> {
        let all = Self::TASK | Self::UI | Self::ABOVE_UI | Self::IRQ;
        (bits != 0 && bits & !all == 0).then_some(Readers(bits))
    }

    pub fn bits(self) -> u8 {
        self.0
    }

    /// Whether a task below the UI task reads the table.
    pub fn has_task(self) -> bool {
        self.0 & Self::TASK != 0
    }
}
