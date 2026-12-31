//! [`Panel`]: what LEARN needs of the device's front: the time, the keys it reads, the parameter page that is open and the light of NO.
use crate::held_keys::KeyIds;
use dkrt_abi::core_api::CoreApi;

/// The part of a service file's [`Host`](crate::Host) that only LEARN uses. Every function is called in the UI task.
pub trait Panel {
    /// The block clock (1500 a second).
    fn now(&self) -> u32;
    /// `None` for a device without the keys.
    fn keys<C: CoreApi>(&self, core: &C) -> Option<KeyIds>;
    /// The parameter page that is open, with no menu, popup or list over it, as an opaque word for the next two calls.
    fn open_page<C: CoreApi>(&self, core: &C) -> Option<usize>;
    /// The track of the page.
    fn page_track(&self, page: usize) -> u32;
    /// The number of the page it shows, which says which page of parameters that is.
    fn page_number(&self, page: usize) -> u32;
    /// The firmware's code of data knob `knob` of the page; 0 for none.
    fn page_code(&self, page: usize, knob: u32) -> u32;
    /// One pulse of the light of NO, `ticks` long (about 8 ms each); the firmware's own light is back after it. Nothing on a device without it.
    fn light<C: CoreApi>(&self, core: &C, ticks: u32);
}
