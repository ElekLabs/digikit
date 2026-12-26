//! Native page logic ported from the image point's `native-page.c` (RC4 decision D8): the page table, the canvas and the state the content callback sees, the clipped canvas with
//! its overlay mask, the page dots and the turn dispatch. Everything is pure; firmware access goes through the traits of `view` (the view's fields and calls) and
//! `surface` (the stock draw routines). The service file wires it (`dks/src/native.rs`: the view, the surfaces and the content callbacks over the firmware).
//! Layout: `record` (the page record: field offsets, `check`, `apply`), `claim` (`PageSet`: the owner and index claims of a load), `page` (one `NativePage`), `page_module` (the module its callbacks belong to), `module_content` (those callbacks, run through the core), `table` (the `PageTable`: registration and lookup), `state` (the `dk_page_state` and its bytes), `canvas` (clipping, planes, mask, every `dk_canvas` call), `canvas_bytes` (the layout numbers of the `dk_canvas` the module sees), `canvas_c` (the C face of the canvas: the `dk_canvas` and its ten calls over a `Canvas`), `dots`, `paint`, `turn`, `machine_type` (which machine the page shows) and `track_machine` (what it may do on that track).
mod bitmap;
mod canvas;
mod canvas_bytes;
mod canvas_c;
mod claim;
mod dots;
pub mod follow;
mod input_event;
pub mod machine_type;
mod module_content;
mod page;
mod page_module;
mod paint;
pub mod record;
pub mod source_knob;
pub mod source_pages;
mod state;
mod surface;
mod table;
pub mod track_machine;
mod turn;
mod view;

#[cfg(test)]
mod fake_firmware;

pub use bitmap::Bitmap;
pub use canvas::{Canvas, Clipped, HEIGHT, MASK_WORDS, ORIGIN_X, PLANE_WORDS, WIDE_WIDTH, WIDTH};
pub use canvas_bytes::{CANVAS_BYTES, CANVAS_CALLS};
pub use canvas_c::CCanvas;
pub use claim::PageSet;
pub use dots::dots;
pub use follow::{Follow, Screen, Voice, PERIOD_BLOCKS};
pub use input_event::{InputEvent, INPUT_EVENT_BYTES};
pub use module_content::ModuleContent;
pub use page::{NativePage, ENCODERS, FLAG_PLAYHEAD, FLAG_STOCK_OVERLAY, FLAG_WIDE_CANVAS};
pub use page_module::PageModule;
pub use paint::{draw, draw_page, overlay, overlay_page, Draw};
pub use state::{State, STATE_BYTES};
pub use surface::{invert_pixels, Stock, Surface, FONT_LARGE, FONT_SMALL};
pub use table::{target, PageTable, PAGES, TYPES};
pub use turn::{turn, turn_page, Event};
pub use view::{Content, View};
