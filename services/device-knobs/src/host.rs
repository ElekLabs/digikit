//! [`Host`]: the firmware as the service reads it. A test puts a fake in its place.
use crate::sound_replacements::SoundReplacements;
use crate::track_knobs::KnobFacts;
use dkrt_abi::core_api::CoreApi;
use dkrt_svc_device_knob_rows::StockRow;

/// The name of a sound or a kit, as its record holds it.
pub type Name = [u8; 16];

/// Where the sounds lie in a kit's record.
#[derive(Clone, Copy)]
pub struct SoundsInKit {
    /// The offset of the sound of track 0.
    pub first: u32,
    /// The bytes from one sound to the next: the size of a sound's record.
    pub stride: u32,
}

pub trait Host {
    /// The facts of the device `id`; `None` for a device without them.
    fn facts(id: u32) -> Option<KnobFacts>;
    /// The firmware as the running image has it: what is found once is found here.
    fn start<C: CoreApi>(core: &C) -> Self;
    /// The stock row of `code`; `None` past the last one.
    fn row(&self, code: u32) -> Option<&StockRow>;
    /// Whether the firmware's encoder turns the knob of `code` in steps, as a list; `None` when the firmware holds no feel for it.
    fn turns_in_steps(&self, code: u32) -> Option<bool>;
    /// Copy the firmware's text at `address` into `out`, up to its NUL; the bytes copied.
    fn text(&self, address: u32, out: &mut [u8]) -> usize;
    /// The filter type of the sound of `track` in the active kit of the device `device`; `None` before there is a kit.
    fn filter_of(&self, device: u32, track: u32) -> Option<u8>;
    /// The names of the sound of `track` and of its kit, as the active kit has them; `None` before there is a kit.
    fn sound_names(&self, track: u32) -> Option<(Name, Name)>;
    /// A number of the active kit, the one whose Sound objects the knobs are: it changes when another kit becomes active; 0 before there is one. It is the same for
    /// one kit after a restart.
    fn live_kit(&self) -> u32;
    /// The number that [`Host::live_kit`] gives while the kit of the record at `record` is the live one; 0 without a project.
    fn kit_place(&self, record: u32) -> u32;
    /// Where the sounds lie in a kit's record, the same in every kit; `None` before there is a kit.
    fn sounds_in_kit(&self) -> Option<SoundsInKit>;
    /// The Sound object of `track` of the live kit, which the stock writes of one sound name; 0 before there is a kit.
    fn track_sound(&self, track: u32) -> u32;
    /// The live stamp of the project: a load and a New give a new one, a save keeps it (findings 229 and 236); 0 while there is no project.
    fn project_stamp(&self) -> u32;
    /// Run `f` on the marks of replaced sounds, with no other task in them.
    fn replacements<R>(&self, f: impl FnOnce(&mut SoundReplacements) -> R) -> R;
    /// The selected pattern, 0 to 127: the pattern of the active kit.
    fn pattern(&self) -> u32;
    /// Whether live recording is on: the firmware then writes a turned knob into steps.
    fn live_recording(&self) -> bool;
    /// Whether grid recording is on: a turn with a TRIG held then goes into that step.
    fn grid_recording(&self) -> bool;
    /// Whether the key of the firmware's id `id` is held.
    fn key_down(&self, id: u32) -> bool;
}
