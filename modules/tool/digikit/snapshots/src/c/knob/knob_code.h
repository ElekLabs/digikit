/* knob_code: the saved form of a knob list, one coder for a snapshot and the way back. It does not ask what kind a knob is.
   Each group of one track and module: track u8, module u32, count u8, then the knobs: the item number as a variable length, for the way back the value from before
   u16, then the target u16. All big-endian. */
#ifndef DK_SNAPSHOTS_KNOB_CODE_H
#define DK_SNAPSHOTS_KNOB_CODE_H
#include "knob_list.h"

/* The most bytes of a list, with or without the values from before: 48 groups of one knob. */
#define KNOB_CODE_MAX (KNOB_LIST_MAX * (6 + 5 + 4))

/* The bytes written to `out`, which holds KNOB_CODE_MAX. */
uint32_t knob_code_put(const knob_list *list, int with_before, uint8_t *out);
/* 0, or -1 for bytes that are not such a list: `list` is then empty. */
int knob_code_get(const uint8_t *in, uint32_t len, int with_before, knob_list *list);

#endif
