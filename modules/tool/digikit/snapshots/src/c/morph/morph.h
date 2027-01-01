/* morph: the owner of MORPH, which moves the knobs between snapshot A and snapshot B. Its position is a parameter, and one pass of the
   UI acts on an ask, once and only when it moved. A, B and the position belong to the project; whether MORPH is on belongs to the way back of a kit. */
#ifndef DK_SNAPSHOTS_MORPH_H
#define DK_SNAPSHOTS_MORPH_H
#include "../snapshot/snapshots.h"

typedef struct morph {
    int32_t value;   /* the position, 0 (A) to MORPH_END (B): the cell of the parameter */
    int32_t applied; /* the position that was acted on last */
    int32_t status;  /* 0, or why the last move wrote nothing */
} morph;

/* Asks for `position`, kept within 0 to MORPH_END: the next pass moves there. A write of the parameter is the same ask: the runtime writes the cell, limited
   to the same range. */
void morph_ask(morph *m, int32_t position);
/* One pass: moves to a new `value`; with none it takes the position that the project holds, so that a project that came shows its own. While `editing` the knobs
   are EDIT's, and a new value is dropped. A move that the device is too busy for is tried again at the next pass. */
void morph_pass(morph *m, const snapshots_calls *calls, int editing);
/* Moves the knobs of the live kit to `position` and puts MORPH on there. 0, or why nothing was written: DK_E_STATE without A and B, DK_E_SET_NOKEY when both
   are empty. */
int32_t morph_move(const snapshots_calls *calls, int32_t position);
/* Puts MORPH off when it is on in the live kit. 0, or why not. */
int32_t morph_off(const snapshots_calls *calls);
/* Makes snapshot `slot` the A or the B end (`is_b`). MORPH is put off in the live kit first, and the other end is freed when it was `slot`. 0, or why not. */
int32_t morph_set_end(const snapshots_calls *calls, int is_b, uint8_t slot);

#endif
