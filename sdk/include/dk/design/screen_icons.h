/**
 * @file dk/design/screen_icons.h
 * The screen icons are small glyphs of 9 by 7 pixels for the heading of a screen.
 *
 * Use them with the plain title bar or the detail list, to show what a heading asks for or tells.
 */
#ifndef DK_DESIGN_SCREEN_ICONS_H
#define DK_DESIGN_SCREEN_ICONS_H
#include <dk/design/glyph.h>

/** The columns of `dk_screen_icon_press`, bit 31 the top row. */
static const uint32_t dk_screen_icon_press_frames[9] = {0x02000000u, 0x22000000u, 0x32000000u,
                                                        0xfa000000u, 0x32000000u, 0x22000000u,
                                                        0x02000000u, 0x00000000u, 0x00000000u};
/** A press: an arrow down on a surface. */
static const dk_glyph dk_screen_icon_press = {9, 7, DK_GLYPH_KIND_STATIC,        0, 1, 0,
                                              0, 0, dk_screen_icon_press_frames, 0, 0};
/** The columns of `dk_screen_icon_move`, bit 31 the top row. */
static const uint32_t dk_screen_icon_move_frames[9] = {0x38000000u, 0x28000000u, 0x28000000u,
                                                       0xee000000u, 0x28000000u, 0x28000000u,
                                                       0x38000000u, 0x00000000u, 0x00000000u};
/** A control of a controller: a fader. */
static const dk_glyph dk_screen_icon_move = {9, 7, DK_GLYPH_KIND_STATIC,       0, 1, 0,
                                             0, 0, dk_screen_icon_move_frames, 0, 0};
/** The columns of `dk_screen_icon_tick`, bit 31 the top row. */
static const uint32_t dk_screen_icon_tick_frames[9] = {0x18000000u, 0x0c000000u, 0x06000000u,
                                                       0x0c000000u, 0x18000000u, 0x30000000u,
                                                       0x60000000u, 0x00000000u, 0x00000000u};
/** Done: a check mark. */
static const dk_glyph dk_screen_icon_tick = {9, 7, DK_GLYPH_KIND_STATIC,       0, 1, 0,
                                             0, 0, dk_screen_icon_tick_frames, 0, 0};
/** The columns of `dk_screen_icon_warn`, bit 31 the top row. */
static const uint32_t dk_screen_icon_warn_frames[9] = {0x00000000u, 0x06000000u, 0x1e000000u,
                                                       0x7e000000u, 0xc4000000u, 0x7e000000u,
                                                       0x1e000000u, 0x06000000u, 0x00000000u};
/** A warning: a triangle with a mark. */
static const dk_glyph dk_screen_icon_warn = {9, 7, DK_GLYPH_KIND_STATIC,       0, 1, 0,
                                             0, 0, dk_screen_icon_warn_frames, 0, 0};

#endif
