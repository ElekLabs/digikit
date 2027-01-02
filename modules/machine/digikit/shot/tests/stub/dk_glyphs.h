/* The generated <dk_glyphs.h> for the host test of the SHOT pages: blank glyphs of the right size (the look is the stories' business). */
#ifndef DK_GLYPHS_H
#define DK_GLYPHS_H
#include <dk/design/glyph.h>
/* One frame for each eighth of a semitone of the tune range -192..192, so a frame is its eighth + 192 whatever the widget's mapping; the first column of frame i is i + 1 in bits 20 and up (a
   blit keeps the 17 top rows, bits 15 to 31) and the host test's `dk_stub_columns_init` sets them, so a test reads the frame a blit got from its first column. */
enum { DK_STUB_TUNE_FRAMES = 385 };
extern uint32_t
    dk_stub_columns[DK_STUB_TUNE_FRAMES *
                    17]; /* defined by the host test, shared by the units that include this */
static const dk_glyph dk_glyph_widget_tune = {.w = 17,
                                              .h = 17,
                                              .kind = DK_GLYPH_KIND_VALUE,
                                              .frame_count = DK_STUB_TUNE_FRAMES,
                                              .frames = dk_stub_columns};
static const dk_glyph dk_glyph_play_slot = {
    .w = 9, .h = 9, .frame_count = 1, .frames = dk_stub_columns};
static const dk_glyph dk_glyph_play_zoom = {
    .w = 9, .h = 9, .frame_count = 1, .frames = dk_stub_columns};
/* the knobs that src/module.c declares */
static const dk_glyph dk_glyph_play_sample = {.w = 9, .h = 9, .frame_count = 1};
static const dk_glyph dk_glyph_play_start_knob = {.w = 9, .h = 9, .frame_count = 1};
static const dk_glyph dk_glyph_play_end_knob = {.w = 9, .h = 9, .frame_count = 1};
static const dk_glyph dk_glyph_play_mode = {.w = 9, .h = 9, .frame_count = 1};
static const dk_glyph dk_glyph_play_loop_knob = {.w = 9, .h = 9, .frame_count = 1};
static const dk_glyph dk_glyph_play_crossfade = {.w = 9, .h = 9, .frame_count = 1};
#endif
