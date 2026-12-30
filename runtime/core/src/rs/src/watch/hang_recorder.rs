//! Writing the hang record and resetting: the one effect of the watch that ends the run, behind a trait so the watch's tests count the calls.
use dkrt_sdk::fault::Hang;

/// Where a DSP hang ends up.
pub(crate) trait HangRecorder {
    /// May the record be written now? Not in a safe boot (a stop there would reset again and again), and not before the first UI pass has run.
    fn may_record(&self) -> bool;
    /// Write the record and reset. On the device this does not return.
    fn record(&self, hang: &Hang);
}

/// The fault record of the firmware (`fault.rs`).
pub(crate) struct FirmwareHangRecorder;

impl HangRecorder for FirmwareHangRecorder {
    fn may_record(&self) -> bool {
        crate::boot::info().safe == 0 && crate::boot::info().ui_reached != 0
    }

    fn record(&self, hang: &Hang) {
        // SAFETY: the UI task calls this; the settings flush and the fault record are its to run.
        unsafe {
            crate::settings::flush_if_dirty();
            crate::fault::write_hang(hang)
        }
    }
}
