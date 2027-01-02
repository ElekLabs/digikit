//! `Link`: the DSP end of the transport, as a fill reaches it.

pub trait Link {
    /// The block clock, 1500 a second.
    fn blocks(&self) -> u32;
    /// The `memory_ack` words of the copy of the DSP's last reply record.
    fn reply(&self) -> [u32; 4];
    /// One frame on the link port; `false` when the port gave it up.
    fn send(&mut self, tag: u32, page: &[u8]) -> bool;
    /// Between two looks at the reply (100 us), so that other tasks run.
    fn sleep(&mut self);
}
