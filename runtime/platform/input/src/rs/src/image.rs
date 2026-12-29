//! The statics of the image: the one KeyCapture and the one slot table.

use dkrt_abi::ui_task::UiTask;
use dkrt_input_keys::{DroppedReleases, KeyCapture, KeySubscribers};

/// The one KeyCapture of the image. Global because `key-walk.s` adds to its first word (the masked counter) and the info table publishes its tables. All zero is the initial state (.bss).
#[no_mangle]
pub static key_capture_state: UiTask<KeyCapture> = UiTask::new(KeyCapture::new());

/// The subscriber slots. Global only because it is the column `key_slots` of the platform table `key_subscribers` (module.toml `[[table]]`): one routine pointer per row, null when free.
#[no_mangle]
pub static key_slots: UiTask<KeySubscribers> = UiTask::new(KeySubscribers::new());

/// The releases that the firmware's button decoder dropped, from the decoder's interrupt (`key-release.s`) to the UI loop's pop. Global because the stub posts to it by name and the info table
/// publishes its counters. It is not a `UiTask`: it is the one value the interrupt and the UI task share, and its own rules make that safe.
#[no_mangle]
pub static key_dropped: DroppedReleases = DroppedReleases::new();
