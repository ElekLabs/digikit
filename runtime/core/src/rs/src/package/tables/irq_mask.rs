/// The interrupt mask a write holds while a reader above the UI task or an interrupt handler could meet the row (`DK_READ_ABOVE_UI`, `DK_READ_IRQ`). The real mask is the
/// platform's (`PLATFORM.irq_mask`); the test counts opens and closes.
pub(crate) trait IrqMask {
    /// Mask interrupts; the old status register for `restore`.
    fn mask(&self) -> u32;
    fn restore(&self, sr: u32);
}

/// The platform's interrupt mask.
pub(crate) struct PlatformMask;

impl IrqMask for PlatformMask {
    fn mask(&self) -> u32 {
        use dkrt_abi::core_api::CoreApi;
        crate::package::core_api::REAL_CORE.irq_mask()
    }

    fn restore(&self, sr: u32) {
        use dkrt_abi::core_api::CoreApi;
        crate::package::core_api::REAL_CORE.irq_restore(sr)
    }
}
