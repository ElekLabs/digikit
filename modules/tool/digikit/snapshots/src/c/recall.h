/* recall: what a press of a snapshot's key writes, and the way back that is left. A decision only: it reads knobs and writes none.
   The rule of the way back: an entry leaves it only when its value is put back, or the hand has moved the knob. */
#ifndef DK_SNAPSHOTS_RECALL_H
#define DK_SNAPSHOTS_RECALL_H
#include "calls.h"
#include "way_back.h"

typedef struct recall_write {
    knob entry; /* the knob and, for one that goes back, the entry that the way back lost */
    int16_t value;
    uint8_t puts_back;
} recall_write;

typedef struct recall {
    recall_write writes[2 * KNOB_LIST_MAX];
    uint8_t count;
    uint8_t missing; /* knobs that are not there now */
    int32_t
        refused; /* 0, or why nothing may be written: a busy knob (DK_E_BUSY), or a way back that is full (DK_E_DECL_FULL) */
    way_back next;
} recall;

/* What is on is put back: only knobs that still hold what we wrote. A knob that cannot be read stays in `next`. */
void recall_off(const way_back *now, const snapshots_calls *calls, recall *out);
/* The key of snapshot `slot` (1 to 16) with the knobs `snapshot`, over the way back `now` of the live kit: the same snapshot goes off; another one goes off and
   this one on in one list, a shared knob written once. */
void recall_press(const way_back *now, uint8_t slot, const knob_list *snapshot,
                  const snapshots_calls *calls, recall *out);

#endif
