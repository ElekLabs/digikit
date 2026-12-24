/**
 * @file dk/design/glyph.h
 *
 * A glyph is a small 1-bit drawing with one or more frames, for example a knob or a switch.
 *
 * Use it to draw an icon or a value on your page with the `glyph` call of the canvas. Include <dk_glyphs.h> in your module and name a glyph `dk_glyph_<family>_<name>`.
 * For example, "widget/knob" is `dk_glyph_widget_knob`, and a '-' in a name becomes '_'. The build makes the glyphs from the default set and the `glyphs/` folder of your module.
 * A glyph that you do not use takes no space.
 *
 * Limits: a glyph is at most 32 rows high. Each column of a frame is one `uint32_t`: bit 31 is the top row, and a set bit is a lit pixel. Column x of frame f is `frames[f * w + x]`.
 */
#ifndef DK_DESIGN_GLYPH_H
#define DK_DESIGN_GLYPH_H
/* For maintainers: patchkit writes dk_glyphs.h and dk_glyphs.c (docs/design/design-system.md, sdk/design). The pixel layout is the firmware's Bitmap, as in services/lfo/src/graph.rs.
   The services draw a parameter's glyph with the rule of dk_glyph_frame_at (services/bitmap, `Shape::frame`); both are tested against sdk/tests/glyph/frame-at.json. */
#include <stdint.h>

/** How the frames of a glyph are chosen. */
typedef enum dk_glyph_kind {
    DK_GLYPH_KIND_STATIC = 0, /**< one frame */
    DK_GLYPH_KIND_VALUE =
        1, /**< frames that cover a range; `value_map` gives the frame for a value */
    DK_GLYPH_KIND_STATES = 2 /**< one frame for each state */
} dk_glyph_kind;

/** The range that the value of a value glyph covers. */
typedef enum dk_glyph_range {
    DK_GLYPH_RANGE_NONE = 0,     /**< not a value glyph */
    DK_GLYPH_RANGE_UNIPOLAR = 1, /**< the value goes from 0 to 1 */
    DK_GLYPH_RANGE_BIPOLAR = 2   /**< the value goes from -1 to 1 */
} dk_glyph_range;

typedef struct dk_glyph dk_glyph; /**< The glyph type. */
/** One glyph. The build makes it: do not write it yourself. */
struct dk_glyph {
    uint8_t w;              /**< columns */
    uint8_t h;              /**< rows, 1 to 32 */
    uint8_t kind;           /**< a `dk_glyph_kind` */
    uint8_t range;          /**< a `dk_glyph_range` */
    uint16_t frame_count;   /**< the number of frames */
    uint16_t value_count;   /**< value glyph: the number of entries in `value_map`, else 0 */
    uint16_t state_count;   /**< states glyph: the number of states, else 0 */
    uint16_t reserved;      /**< 0 */
    const uint32_t *frames; /**< `frame_count * w` columns */
    /**< value glyph: the frame for each step of the range; else NULL */
    const uint16_t *value_map;
    /**< states glyph: the names; state i is frame i; else NULL */
    const char *const *state_names;
};

/**
 * Returns the frame of a glyph for a value in the range `min` to `max`. A value outside the range counts as the nearest end.
 * A static glyph gives frame 0. A value glyph gives the frame of the nearest step. A states glyph gives state `(value - min) / 256`, rounded, up to the last state.
 * A knob value is its number times 256.
 * @param g the glyph
 * @param value the value, in the units of the range
 * @param min the lowest value of the range
 * @param max the highest value of the range
 * @return the frame, below `frame_count` for a glyph that the build made
 */
static inline uint32_t dk_glyph_frame_at(const dk_glyph *g, int32_t value, int32_t min, int32_t max)
{
    int64_t span = (int64_t)max - min, along;
    int64_t n;
    if (span < 1)
        span = 1;
    along = (int64_t)value - min;
    if (along < 0)
        along = 0;
    if (along > span)
        along = span;
    if (g->kind == DK_GLYPH_KIND_VALUE) {
        n = g->value_map ? g->value_count : 0;
        if (n > 1)
            return g->value_map[(along * (n - 1) + span / 2) / span];
        if (n == 1)
            return g->value_map[0];
        n = g->frame_count;
        return (uint32_t)((along * (n > 0 ? n - 1 : 0) + span / 2) / span);
    }
    if (g->kind == DK_GLYPH_KIND_STATES) {
        int64_t last = g->state_count > 1 ? g->state_count - 1 : 0;
        int64_t i = ((int64_t)value - min > 0 ? ((int64_t)value - min + 128) / 256 : 0);
        return (uint32_t)(i < last ? i : last);
    }
    return 0;
}
#endif
