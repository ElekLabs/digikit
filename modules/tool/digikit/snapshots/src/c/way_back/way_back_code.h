/* way_back_code: the saved form of a way back: a version, the slot with EDIT's bit, then the knobs (knob/knob_code.h). */
#ifndef DK_SNAPSHOTS_WAY_BACK_CODE_H
#define DK_SNAPSHOTS_WAY_BACK_CODE_H
#include "../knob/knob_code.h"
#include "way_back.h"

#define WAY_BACK_HEAD 2u /* version, slot */
#define WAY_BACK_MAX (WAY_BACK_HEAD + KNOB_CODE_MAX)

/* Writes the way back to `out`, which holds WAY_BACK_MAX; the bytes written. */
uint32_t way_back_put(const way_back *back, uint8_t *out);
/* 0, or -1 for bytes that are no way back: `back` is then clear. */
int way_back_get(const uint8_t *in, uint32_t len, way_back *back);

#endif
