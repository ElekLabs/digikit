//! The exports of the file: the calls a module makes (`dk_shortcuts_*`). Each takes the service's owner and hands its arguments to `dkrt_svc_shortcuts::module_calls`, which checks
//! them. Without the owner (a call of the service is running already, such as a module's action that the service fired) the call is refused with `E_BUSY`.
mod capture;
mod check;
mod list;
mod mode;

pub use capture::{dk_shortcuts_capture, dk_shortcuts_capture_cancel, dk_shortcuts_capture_result};
pub use check::dk_shortcuts_check;
pub use list::{dk_shortcuts_list, dk_shortcuts_revision};
pub use mode::{dk_shortcuts_mode_begin, dk_shortcuts_mode_end};
