/* learn_icons: the 9 x 7 icons of the step header of LEARN, one word for each column, bit 31 the top row. */
#ifndef MIDI_LEARN_ICONS_H
#define MIDI_LEARN_ICONS_H
#include <dk/design/glyph.h>

static const uint32_t learn_icon_turn_frames[9] = {0x78000000u, 0x84000000u, 0x82000000u,
                                                   0xb2000000u, 0x62000000u, 0xe4000000u,
                                                   0x08000000u, 0x00000000u, 0x00000000u};
static const dk_glyph learn_icon_turn = {9, 7, DK_GLYPH_KIND_STATIC,   0, 1, 0,
                                         0, 0, learn_icon_turn_frames, 0, 0};
static const uint32_t learn_icon_move_frames[9] = {0x38000000u, 0x28000000u, 0x28000000u,
                                                   0xee000000u, 0x28000000u, 0x28000000u,
                                                   0x38000000u, 0x00000000u, 0x00000000u};
static const dk_glyph learn_icon_move = {9, 7, DK_GLYPH_KIND_STATIC,   0, 1, 0,
                                         0, 0, learn_icon_move_frames, 0, 0};
static const uint32_t learn_icon_tick_frames[9] = {0x18000000u, 0x0c000000u, 0x06000000u,
                                                   0x0c000000u, 0x18000000u, 0x30000000u,
                                                   0x60000000u, 0x00000000u, 0x00000000u};
static const dk_glyph learn_icon_tick = {9, 7, DK_GLYPH_KIND_STATIC,   0, 1, 0,
                                         0, 0, learn_icon_tick_frames, 0, 0};
static const uint32_t learn_icon_warn_frames[9] = {0x00000000u, 0x06000000u, 0x1e000000u,
                                                   0x7e000000u, 0xc4000000u, 0x7e000000u,
                                                   0x1e000000u, 0x06000000u, 0x00000000u};
static const dk_glyph learn_icon_warn = {9, 7, DK_GLYPH_KIND_STATIC,   0, 1, 0,
                                         0, 0, learn_icon_warn_frames, 0, 0};

#endif
