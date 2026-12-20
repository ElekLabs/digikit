//! `TrigLook`: the LED values of the trig keys that differ between devices (finding 205 section 1).
//!
//! One impl a device (`Dt2TrigLook`, `Dn2TrigLook`, `StTrigLook`), the values the device's firmware gives and the look the service rests a trig with. The trait has no default method: an impl that lacks one
//! does not compile. The service file picks its impl at build time beside the tracks facet (`dks/src/device_tracks.rs`), so `TrigLed` is monomorphised for the one device: no run-time choice, no `dyn`.
mod dn2;
mod dt2;
mod st;

pub use dn2::Dn2TrigLook;
pub use dt2::Dt2TrigLook;
pub use st::StTrigLook;

pub trait TrigLook {
    /// The value (the LED setter's last argument) the grid's step loop gives a programmed trig that plays, in the layer of the trig keys. The device's firmware chooses it.
    fn plain() -> u32;
    /// The value shown for a programmed trig the track's step mask rests in the pass playing now: a look chosen for the device, never the playing, muted or edited values of the grid.
    fn rested() -> u32;
}
