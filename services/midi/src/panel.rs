//! [`Panel`]: what LEARN needs of the device's front: the time, the keys it reads, the parameter page that is open, the module parameters and the light of NO.
use crate::control_word::ControlWord;
use crate::learn::KeyIds;
use dkrt_abi::binding::TargetId;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::Status;

/// The part of a service file's [`Host`](crate::Host) that only LEARN uses. Every function but [`word`](Panel::word) is called in the UI task.
pub trait Panel {
    fn word(&self) -> &'static ControlWord;
    /// The block clock (1500 a second).
    fn now(&self) -> u32;
    /// `None` for a device without the keys.
    fn keys<C: CoreApi>(&self, core: &C) -> Option<KeyIds>;
    /// The address of the file's key routine, for the table `key_subscribers`.
    fn key_routine(&self) -> u32;
    /// The parameter page that is open, with no menu, popup or list over it, as an opaque word for the next two calls.
    fn open_page<C: CoreApi>(&self, core: &C) -> Option<usize>;
    /// The track of the page.
    fn page_track(&self, page: usize) -> u32;
    /// The firmware's code of data knob `knob` of the page; 0 for none.
    fn page_code(&self, page: usize, knob: u32) -> u32;
    /// The module parameter after `p` (all zero: the first); false after the last.
    fn next_parameter(&self, p: &mut TargetId) -> bool;
    /// The label of a module parameter, NUL-padded.
    fn parameter_label(&self, p: TargetId, out: &mut [u8; LABEL_BYTES]) -> Result<(), Status>;
    /// One pulse of the light of NO, `ticks` long (about 8 ms each); the firmware's own light is back after it. Nothing on a device without it.
    fn light<C: CoreApi>(&self, core: &C, ticks: u32);
}

/// The bytes of a parameter's label (`dk_param_info_t::label`).
pub const LABEL_BYTES: usize = 32;
