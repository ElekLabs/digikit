/* recall: what a press of a snapshot's key writes, and the way back that is left. A decision only: it reads knobs and writes none. */
#ifndef DK_SNAPSHOTS_RECALL_H
#define DK_SNAPSHOTS_RECALL_H
#include "calls.h"
#include "way_back.h"

typedef struct recall_write {
    dk_param_id id;
    uint8_t track;
    int16_t value;
} recall_write;

typedef struct recall {
    recall_write writes[2 * KNOB_LIST_MAX];
    uint8_t count;
    uint8_t missing; /* knobs that are not there now */
    way_back next;
} recall;

/* What is on is put back: only knobs that still hold what we wrote. */
void recall_off(const way_back *now, const snapshots_calls *calls, recall *out);
/* The key of snapshot `slot` (1 to 16) with the knobs `snapshot`, in the live kit `kit`: the same snapshot on in this kit goes off; another one goes off and this
   one on in one list, a shared knob written once. */
void recall_press(const way_back *now, uint8_t slot, const knob_list *snapshot, uint32_t kit,
                  const snapshots_calls *calls, recall *out);

#endif
