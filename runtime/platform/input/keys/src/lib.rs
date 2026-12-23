//! core/input key capture (docs/plans/shortcuts.md 8.5, 8.5a, 8.12a).
//!
//! Every key event of the panel passes the firmware's key walker once, in the UI task, before any view. The owners here decide who receives it:
//! - [`KeyCapture`]: one [`Receiver`] per firmware key index, the claim rules, the routing of the up and the repeats, the unwind of a view that closes, the counters.
//! - [`KeySubscribers`]: the slots of the subscribers that are offered every event.
//! - [`DroppedReleases`]: the records of the key releases that the firmware's decoder drops, posted from the panel interrupt and taken in the UI task.
//! - [`KeyWalk`]: one event through the subscribers and then through the capture; it answers [`Disposition`].
//!
//! The crate is neutral: it holds no static and calls no firmware. The object crate (`src/rs`) owns the one instance of the image and the C seams over it; the host tests run here.
//! Interior mutability (`Cell`) keeps every verb `&self`, because core/ui's route function re-enters the capture (`key_claim`, `key_unwind`) while a verb of it runs.
#![cfg_attr(not(test), no_std)]

mod count;
mod counters;
mod disposition;
mod dropped_releases;
mod firmware_key;
mod key_capture;
mod key_event;
mod key_flags;
mod key_walk;
mod panel_code;
mod receiver;
mod route;
mod slot_set;
mod subscriber_slot;
mod subscribers;
mod ui_task;
mod view_cookie;

pub use counters::Counters;
pub use disposition::Disposition;
pub use dropped_releases::{
    Dropped, DroppedCounters, DroppedReleases, DROPPED_SLOTS, DROPPED_TYPE,
};
pub use firmware_key::{FirmwareKey, KEYS};
pub use key_capture::KeyCapture;
pub use key_event::KeyEvent;
pub use key_flags::KeyFlags;
pub use key_walk::KeyWalk;
pub use panel_code::PanelCode;
pub use receiver::Receiver;
pub use route::{Route, RouteFn};
pub use slot_set::SlotSet;
pub use subscriber_slot::SubscriberSlot;
pub use subscribers::{KeySubscribers, SubscribeError, Subscriber, SLOTS};
pub use ui_task::UiTask;
pub use view_cookie::ViewCookie;
