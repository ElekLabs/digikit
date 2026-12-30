/* empty_picture: the picture of the empty list: a knob of the device and a controller, 80 x 22, one word for each column, bit 31 the top row. The empty page puts it
 * in the middle of the rows above its words. */
#ifndef MIDI_EMPTY_PICTURE_H
#define MIDI_EMPTY_PICTURE_H
#include <dk/design/glyph.h>

static const uint32_t empty_picture_frames[80] = {
    0x00000000u, 0x00000000u, 0x00000000u, 0x00000000u, 0x00128000u, 0x00e04000u, 0x03e01000u,
    0x07e00400u, 0x0f800000u, 0x0f000000u, 0x1e000000u, 0x1c000000u, 0x3c000000u, 0x38000000u,
    0x38000000u, 0x38040000u, 0x38080000u, 0x38180000u, 0x3c100000u, 0x1c200000u, 0x1e200000u,
    0x1f400000u, 0x0f800000u, 0x07e00800u, 0x03f00000u, 0x00f05000u, 0x00350000u, 0x00000000u,
    0x00000000u, 0x00000000u, 0x00000000u, 0x00040000u, 0x00000000u, 0x00000000u, 0x00040000u,
    0x00000000u, 0x00000000u, 0x00040000u, 0x00000000u, 0x00000000u, 0x00040000u, 0x00000000u,
    0x00000000u, 0x00040000u, 0x00000000u, 0x00000000u, 0x00040000u, 0x00000000u, 0x00000000u,
    0x00040000u, 0x00000000u, 0x00000000u, 0x00000000u, 0x03fff800u, 0x02000800u, 0x02000800u,
    0x02710800u, 0x0253c800u, 0x02710800u, 0x02000800u, 0x02000800u, 0x02000800u, 0x02708800u,
    0x0253c800u, 0x02708800u, 0x02000800u, 0x02000800u, 0x02000800u, 0x02710800u, 0x0253c800u,
    0x02710800u, 0x02000800u, 0x02000800u, 0x02000800u, 0x02708800u, 0x0253c800u, 0x02708800u,
    0x02000800u, 0x02000800u, 0x03fff800u};
static const dk_glyph empty_picture = {80, 22, DK_GLYPH_KIND_STATIC, 0, 1, 0,
                                       0,  0,  empty_picture_frames, 0, 0};

#endif
