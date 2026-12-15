/* The generated <dk_glyphs.h> for the host test of the SHOT pages: blank glyphs of the right size (the look is the stories' business). */
#ifndef DK_GLYPHS_H
#define DK_GLYPHS_H
#include <dk/design/glyph.h>
/* the first column of frame i is i + 1 in bits 20 and up (a blit keeps the 17 top rows, bits 15 to 31), so a test reads the frame a blit got from its first column */
static const uint32_t dk_stub_columns[25 * 17] = {
    [0] = 1u << 20,    [17] = 2u << 20,   [34] = 3u << 20,   [51] = 4u << 20,   [68] = 5u << 20,
    [85] = 6u << 20,   [102] = 7u << 20,  [119] = 8u << 20,  [136] = 9u << 20,  [153] = 10u << 20,
    [170] = 11u << 20, [187] = 12u << 20, [204] = 13u << 20, [221] = 14u << 20, [238] = 15u << 20,
    [255] = 16u << 20, [272] = 17u << 20, [289] = 18u << 20, [306] = 19u << 20, [323] = 20u << 20,
    [340] = 21u << 20, [357] = 22u << 20, [374] = 23u << 20, [391] = 24u << 20, [408] = 25u << 20};
static const dk_glyph dk_glyph_widget_tune = {
    .w = 17, .h = 17, .kind = DK_GLYPH_KIND_VALUE, .frame_count = 25, .frames = dk_stub_columns};
static const dk_glyph dk_glyph_play_slot = {
    .w = 9, .h = 9, .frame_count = 1, .frames = dk_stub_columns};
static const dk_glyph dk_glyph_play_zoom = {
    .w = 9, .h = 9, .frame_count = 1, .frames = dk_stub_columns};
#endif
