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

typedef enum dk_glyph_kind {
    DK_GLYPH_KIND_STATIC = 0, /* one frame */
    DK_GLYPH_KIND_VALUE = 1,  /* frames sampled over a range, picked through value_map */
    DK_GLYPH_KIND_STATES = 2  /* one frame per named state */
} dk_glyph_kind;

typedef enum dk_glyph_range {
    DK_GLYPH_RANGE_NONE = 0,     /* not a value glyph */
    DK_GLYPH_RANGE_UNIPOLAR = 1, /* v in [0, 1] */
    DK_GLYPH_RANGE_BIPOLAR = 2   /* v in [-1, 1] */
} dk_glyph_range;

typedef struct dk_glyph dk_glyph; /* also declared by <dk/gen/imports.h> */
struct dk_glyph {
    uint8_t w;     /* columns */
    uint8_t h;     /* rows, 1 to 32 */
    uint8_t kind;  /* dk_glyph_kind */
    uint8_t range; /* dk_glyph_range */
    uint16_t frame_count;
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
#endif
