/// `dk_canvas` (sdk/include/dk/platform/canvas.h) as the ColdFire lays it out in memory: the width and the height, then the ten calls in the order of the header (text,
/// fill_rect, invert_rect, frame_rect, text_width, text_in, text_width_in, blit, glyph, text_height_in), each a 4-byte function address. `canvas_c::CCanvas` has this layout, with its own
/// state after it.
///
/// `tests/fixtures/modules/native-page/src/frame-layout.h` repeats the offsets and the fixture module asserts them against the struct.
pub const CANVAS_CALLS: usize = 10;
pub const OFF_CANVAS_WIDTH: usize = 0;
pub const OFF_CANVAS_HEIGHT: usize = 4;
pub const OFF_CANVAS_CALLS: usize = 8;
pub const CANVAS_BYTES: usize = OFF_CANVAS_CALLS + 4 * CANVAS_CALLS;
