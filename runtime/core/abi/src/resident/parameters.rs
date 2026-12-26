//! `ParameterFns`: the firmware's own functions of a parameter call. Each is `None` on a device that does not have it (`ports/fw`), so a package never calls 0.

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ParameterFns {
    /// `cf.project.fn.singleton`: the project's address, 0 before it is made.
    pub project: Option<unsafe extern "C" fn() -> u32>,
    /// `cf.param.fn.object_of`: `(project, code, track)`, the parameter object or null. It checks no track.
    pub object_of: Option<unsafe extern "C" fn(*mut u8, u32, u32) -> *mut u8>,
    /// `cf.param.fn.set_value`: `(object, code, raw, track, record step lock, send MIDI, tell the page)`. It checks no track.
    pub set_value: Option<unsafe extern "C" fn(*const u8, u32, i32, u32, u32, u32, u32) -> u32>,
    /// `cf.input.fn.key_down`: 1 while the logical key is held.
    pub key_down: Option<unsafe extern "C" fn(u32) -> u32>,
    /// `cf.view.fn.invalidate`: draw the view again at the next paint.
    pub invalidate: Option<unsafe extern "C" fn(*mut u8)>,
}
