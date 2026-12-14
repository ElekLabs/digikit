/// `dk_canvas` (sdk/include/dk/platform/canvas.h) as the ColdFire lays it out in memory: the width and the height, then the nine calls in the order of the header (text,
/// fill_rect, invert_rect, frame_rect, text_width, text_in, text_width_in, blit, glyph), each a 4-byte function address.
///
/// `tests/fixtures/modules/native-page/src/frame-layout.h` repeats the offsets and the fixture module asserts them against the struct.
pub const CANVAS_CALLS: usize = 9;
pub const OFF_CANVAS_WIDTH: usize = 0;
pub const OFF_CANVAS_HEIGHT: usize = 4;
pub const OFF_CANVAS_CALLS: usize = 8;
pub const CANVAS_BYTES: usize = OFF_CANVAS_CALLS + 4 * CANVAS_CALLS;

/// The canvas a draw callback is given: `calls` are the addresses of the nine calls.
pub fn canvas_bytes(width: u32, height: u32, calls: [u32; CANVAS_CALLS]) -> [u8; CANVAS_BYTES] {
    let mut out = [0u8; CANVAS_BYTES];
    out[OFF_CANVAS_WIDTH..OFF_CANVAS_WIDTH + 4].copy_from_slice(&width.to_be_bytes());
    out[OFF_CANVAS_HEIGHT..OFF_CANVAS_HEIGHT + 4].copy_from_slice(&height.to_be_bytes());
    for (i, call) in calls.iter().enumerate() {
        let at = OFF_CANVAS_CALLS + 4 * i;
        out[at..at + 4].copy_from_slice(&call.to_be_bytes());
    }
    out
}
