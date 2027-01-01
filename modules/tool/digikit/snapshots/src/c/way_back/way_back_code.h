/* way_back_code: the saved form of a way back: a version, the slot with EDIT's bit, for MORPH a bit for each knob that it left and a bit for each track that it left, then the knobs
   (knob/knob_code.h). */
#ifndef DK_SNAPSHOTS_WAY_BACK_CODE_H
#define DK_SNAPSHOTS_WAY_BACK_CODE_H
#include "../knob/knob_code.h"
#include "way_back.h"

#define WAY_BACK_HEAD 2u                          /* version, slot */
#define WAY_BACK_LEFT ((KNOB_LIST_MAX + 7u) / 8u) /* the bytes of the left knobs, for MORPH */
#define WAY_BACK_TRACKS 2u                        /* the bytes of the left tracks, for MORPH */
#define WAY_BACK_MAX (WAY_BACK_HEAD + WAY_BACK_LEFT + WAY_BACK_TRACKS + KNOB_CODE_MAX)

/* Writes the way back to `out`, which holds WAY_BACK_MAX; the bytes written. */
uint32_t way_back_put(const way_back *back, uint8_t *out);
/* 0, or -1 for bytes that are no way back: `back` is then clear. */
int way_back_get(const uint8_t *in, uint32_t len, way_back *back);

#endif
