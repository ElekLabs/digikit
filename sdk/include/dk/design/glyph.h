/* <dk/design/glyph.h>: the type of a digikit glyph, the 1-bit artwork of the design system (sdk/design). The data is generated: patchkit
   writes dk_glyphs.h and dk_glyphs.c for a module whose sources include dk_glyphs.h, from the default glyph set and the module's own glyphs/ folder
   (docs/design/design-system.md). A module includes <dk_glyphs.h> and names a glyph as dk_glyph_<family>_<name> (widget/knob is
   dk_glyph_widget_knob, a '-' becomes '_'). A glyph no source names costs nothing.

   Pixel layout, the firmware's Bitmap: one uint32_t per column. Bit 31 is row 0, bit 30 row 1, down to bit 0 for row 31 (the rule of
   services/lfo/src/graph.rs, `t[c] |= 1 << (31 - k)`); a set bit is a lit pixel. A glyph is at most 32 rows high.
   Frame f, column x is frames[f * w + x]. */
#ifndef DK_DESIGN_GLYPH_H
#define DK_DESIGN_GLYPH_H
#include <stdint.h>

/** How the frames of a glyph are chosen. */
typedef enum dk_glyph_kind {
    DK_GLYPH_KIND_STATIC = 0, /* one frame */
    DK_GLYPH_KIND_VALUE = 1,  /* frames sampled over a range, picked through value_map */
    DK_GLYPH_KIND_STATES = 2  /* one frame per named state */
} dk_glyph_kind;

/** The range that the value of a value glyph covers. */
typedef enum dk_glyph_range {
    DK_GLYPH_RANGE_NONE = 0,     /* not a value glyph */
    DK_GLYPH_RANGE_UNIPOLAR = 1, /* v in [0, 1] */
    DK_GLYPH_RANGE_BIPOLAR = 2   /* v in [-1, 1] */
} dk_glyph_range;

typedef struct dk_glyph dk_glyph; /* also declared by <dk/shared/imports.h> */
/** One digikit glyph: its size, its frames and how a value picks a frame. patchkit writes it. */
struct dk_glyph {
    uint8_t w;            /* columns */
    uint8_t h;            /* rows, 1 to 32 */
    uint8_t kind;         /* dk_glyph_kind */
    uint8_t range;        /* dk_glyph_range */
    uint16_t frame_count; /* the number of frames */
    uint16_t value_count; /* value glyph: entries of value_map, else 0 */
    uint16_t state_count; /* states glyph: entries of state_names, else 0 */
    uint16_t
        reserved; /* 0; keeps the pointers at offsets 12, 16 and 20 whatever the alignment of the compiler (the service reads the struct by offset) */
    const uint32_t *frames; /* frame_count * w columns */
    /* value glyph: value_map[i] is the frame for sample i of the range (equal neighbouring frames are stored once); else NULL */
    const uint16_t *value_map;
    /* states glyph: the state names, state i is frame i; else NULL */
    const char *const *state_names;
};

/* The frame of `g` for the value `value` of a parameter of the range `min` to `max` (`value` is in the units of the range; a knob's raw value is its unit times 256).
   The services draw a parameter's glyph with the same rule (services/bitmap, `Shape::frame`), and both are tested against sdk/tests/glyph/frame-at.json.
   - static: frame 0;
   - value: sample i of the n entries of value_map is the value min + (max - min) * i / (n - 1), so the nearest sample picks value_map[i]; a glyph with no map
     spreads its frames the same way (one map entry: that frame);
   - states: state i is the knob unit i above the minimum, that is `value - min` in 256ths, rounded.
   The result is below frame_count for a well-formed glyph; a canvas `glyph` call clamps it anyway. */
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
