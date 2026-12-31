/* way_back: what is on in one kit, and how to put it back: the knobs, their values from before and what we wrote. The store keeps one for each kit. */
#ifndef DK_SNAPSHOTS_WAY_BACK_H
#define DK_SNAPSHOTS_WAY_BACK_H
#include "knob_code.h"

/* `slot`: the snapshot that is on, 1 to 16; 0: none, and the knobs wait to be put back (a knob that could not be read).
   `edit`: EDIT of snapshot `slot` wrote it and has not ended. Such a way back is kept also with no knob in it. */
typedef struct way_back {
    uint8_t slot;
    uint8_t edit;
    knob_list knobs;
} way_back;

#define WAY_BACK_HEAD 2u /* version, slot */
#define WAY_BACK_MAX (WAY_BACK_HEAD + KNOB_CODE_MAX)

/* Writes the way back to `out`, which holds WAY_BACK_MAX; the bytes written. */
uint32_t way_back_put(const way_back *back, uint8_t *out);
/* 0, or -1 for bytes that are no way back: `back` is then off. */
int way_back_get(const uint8_t *in, uint32_t len, way_back *back);
void way_back_clear(way_back *back);

#endif
