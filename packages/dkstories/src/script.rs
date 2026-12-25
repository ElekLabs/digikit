//! The key-script player of the stories: a script of `dk_input_event` values and block-clock advances driven through the real behaviours of `dkcontrols` (the `Focus` route the device uses),
//! one frame state after each step. The C side is `sdk/stories/script.h`.
mod c_types;
mod export;
mod list_browser;
mod player;
mod shortcuts_page;
mod story_cells;
