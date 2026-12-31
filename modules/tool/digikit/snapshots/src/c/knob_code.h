/* knob_code: the saved form of a knob list, one coder for a snapshot and the way back. It does not ask what kind a knob is.
   Each group of one track and module: track u8, module u32, count u8, then the knobs: the item number as a variable length, the value u16 and, for the way back,
   what we wrote u16. All big-endian. */
#ifndef DK_SNAPSHOTS_KNOB_CODE_H
#define DK_SNAPSHOTS_KNOB_CODE_H
#include "knob_list.h"

/* The most bytes of a list, with or without the written values: 48 groups of one knob. */
#define KNOB_CODE_MAX (KNOB_LIST_MAX * (6 + 5 + 4))

/* The bytes written to `out`, which holds KNOB_CODE_MAX. */
uint32_t knob_code_put(const knob_list *list, int written, uint8_t *out);
/* 0, or -1 for bytes that are not such a list: `list` is then empty. */
int knob_code_get(const uint8_t *in, uint32_t len, int written, knob_list *list);

#endif
