//! `FirmwareViewPage`: the page of 16 steps the trig keys show, as the service file reads it (`ViewPage`).
//!
//! The page lives in the project's settings, the object the firmware's page views read the selected track from: `cf.project.fn.singleton` gives the project, `cf.project.fn.settings` its settings
//! (project + 0x30), and `cf.page.fn.view_page` the page (the sibling of `cf.page.fn.view_track`: it takes the settings, asks their virtual getter for the value record and reads the word at +0x18 of it). The externs are `seq_project_singleton`, `seq_project_settings` and
//! `seq_view_page` (`[object.externs]` of `module.toml`): `patchkit pack` makes each the import `dk_fw_<hash>`, which the loader resolves from the port file. The calls read plain words and run in the UI task.
//! A function the port marks absent for the firmware resolves to address 0: the read is `E_NOT_FOUND`, never a call through 0. On a host build there is no firmware: no project yet.
use dkrt_sdk::E_BUSY;
#[cfg(target_arch = "m68k")]
use dkrt_sdk::E_NOT_FOUND;
use dkrt_svc_rt::dkrt_abi::provider::Status;
use dkrt_svc_sequencer::ViewPage;

pub struct FirmwareViewPage;

#[cfg(target_arch = "m68k")]
impl ViewPage for FirmwareViewPage {
    fn page() -> Result<u32, Status> {
        extern "C" {
            fn seq_project_singleton() -> u32;
            fn seq_project_settings(project: u32) -> u32;
            fn seq_view_page(settings: u32) -> u32;
        }
        let absent = [
            seq_project_singleton as usize,
            seq_project_settings as usize,
            seq_view_page as usize,
        ]
        .into_iter()
        .any(|f| core::hint::black_box(f) == 0);
        if absent {
            return Err(E_NOT_FOUND);
        }
        // SAFETY: the port file resolves the symbols to the firmware's accessors; each reads words of the project, and the project is checked for null first
        unsafe {
            match seq_project_singleton() {
                0 => Err(E_BUSY),
                project => Ok(seq_view_page(seq_project_settings(project))),
            }
        }
    }
}

#[cfg(not(target_arch = "m68k"))]
impl ViewPage for FirmwareViewPage {
    fn page() -> Result<u32, Status> {
        Err(E_BUSY)
    }
}
