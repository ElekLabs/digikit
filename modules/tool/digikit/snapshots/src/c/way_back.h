/* way_back: what is on, and how to put it back: the knobs, their values from before and what we wrote, in the kit that they were written to. */
#ifndef DK_SNAPSHOTS_WAY_BACK_H
#define DK_SNAPSHOTS_WAY_BACK_H
#include "knob_code.h"

/* `slot`: the snapshot that is on, 1 to 16; 0 with knobs: the changes of EDIT. */
typedef struct way_back {
    uint8_t slot;
    uint32_t kit;
    knob_list knobs;
} way_back;

#define WAY_BACK_HEAD 8u /* version, slot, kit u32, length u16 */
#define WAY_BACK_MAX (WAY_BACK_HEAD + KNOB_CODE_MAX)

/* Writes `size` bytes: the way back, then zeros. `size` is the room kept for it; 0 bytes are written when it does not fit. */
uint32_t way_back_put(const way_back *back, uint8_t *out, uint32_t size);
/* 0, or -1 for bytes that are no way back: `back` is then off. */
int way_back_get(const uint8_t *in, uint32_t len, way_back *back);
void way_back_clear(way_back *back);

#endif
