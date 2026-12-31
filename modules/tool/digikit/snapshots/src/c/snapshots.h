/* snapshots: the owner of the whole. It carries out what recall decides: the way back of the live kit is kept before a knob is written, so that a project that is
   saved while a snapshot is on holds both, and a project that takes no write refuses the key before a knob moves. */
#ifndef DK_SNAPSHOTS_H
#define DK_SNAPSHOTS_H
#include "recall.h"
#include "snapshot_store.h"

enum snapshots_said {
    SNAPSHOTS_ON,
    SNAPSHOTS_OFF,
    SNAPSHOTS_EMPTY,
    SNAPSHOTS_BROKEN,
    SNAPSHOTS_REFUSED, /* `status` says why */
};

typedef struct snapshots_answer {
    enum snapshots_said said;
    uint8_t slot;
    uint8_t missing;
    int32_t status;
} snapshots_answer;

/* The key of snapshot `slot`, 1 to 16: on, or off when it is on in the live kit. */
snapshots_answer snapshots_press(const snapshots_calls *calls, uint8_t slot);
/* Puts back what waits in the live kit while no snapshot is on. */
void snapshots_settle(const snapshots_calls *calls);
/* The snapshot that is on in the live kit, 0 for none. */
uint8_t snapshots_on(const snapshots_calls *calls);

#endif
