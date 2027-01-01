/* recall: what a press of a snapshot's key writes, and the way back that is left. A decision only: it reads knobs and writes none. An entry leaves the way back
   when its value is put back or the hand has moved the knob (A, B of rules/rules.h); an entry that MORPH has left counts as none. */
#ifndef DK_SNAPSHOTS_RECALL_H
#define DK_SNAPSHOTS_RECALL_H
#include "../rules/rules.h"
#include "way_back.h"

typedef struct recall_write {
    knob entry; /* the knob and, for one that goes back, the entry that the way back lost */
    int16_t value;
    int16_t was;       /* what the knob holds before the write */
    uint8_t puts_back; /* the way back has lost the entry */
    uint8_t done;      /* the knob took the value; set by who writes it */
} recall_write;

typedef struct recall {
    recall_write writes[2 * KNOB_LIST_MAX];
    uint8_t count;
    uint8_t missing; /* knobs that are not there now */
    int32_t
        refused; /* 0, or why nothing may be written: a knob that is not known (C), or a way back that is full */
    way_back next;
} recall;

/* An empty plan with an empty way back. */
void recall_clear(recall *out);
/* What a read of the knob of `k` tells, with `*current` when it is there. A knob that is not known refuses the plan (C); a missing one is counted. */
rules_knob recall_look(const snapshots_calls *calls, const knob *k, int16_t *current, recall *out);
/* A write of the plan. `puts_back`: the way back has lost the entry. */
void recall_write_knob(recall *out, const knob *entry, int16_t value, int16_t was, int puts_back);
/* Keeps the entry in the way back of the plan, or refuses the plan. */
void recall_hold(recall *out, const knob *entry, const snapshots_calls *calls);
/* `recall_hold` for the next knob of a walk in the order of `knob_order`. */
void recall_hold_next(recall *out, const knob *entry, const snapshots_calls *calls);
/* What is on is put back: only knobs that still hold what we wrote. A knob that is not there stays in `next`. */
void recall_off(const way_back *now, const snapshots_calls *calls, recall *out);
/* One knob of `now` is put back and leaves it, when it still holds what we wrote; one that the hand moved only leaves; one that is not there stays. The rest of
   `now` stays as it is. */
void recall_release(const way_back *now, dk_param_id id, uint8_t track,
                    const snapshots_calls *calls, recall *out);
/* Snapshot `slot` (1 to 16) with the knobs `snapshot` goes on over `now`, the way back of the live kit: what was on goes back and this one is written, in one
   list, a shared knob once. */
void recall_on(const way_back *now, uint8_t slot, const knob_list *snapshot,
               const snapshots_calls *calls, recall *out);

#endif
