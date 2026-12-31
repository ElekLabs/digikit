/* watch: the look at the live kit while it has a way back and no EDIT runs. It ends the way back of a track that got new content (E of rules/rules.h) and puts
   back what waits. A way back that another press or another project wrote is looked at anew, with nothing compared. All zero watches nothing. */
#ifndef DK_SNAPSHOTS_WATCH_H
#define DK_SNAPSHOTS_WATCH_H
#include "knob_values.h"

typedef struct watch {
    knob_values seen;
    uint32_t kit;
    uint32_t stamp; /* of the way back that `seen` belongs to */
    uint8_t next;   /* the track of the next pass */
} watch;

/* One pass: the selected track and the next one in turn. */
void watch_pass(watch *w, const snapshots_calls *calls);
/* All tracks: before a key that writes, so that new content that no pass saw yet is not written over. */
void watch_catch_up(watch *w, const snapshots_calls *calls);
/* Frees the memory; the next pass looks anew. */
void watch_drop(watch *w, const snapshots_calls *calls);

#endif
