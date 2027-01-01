/* Whether the ColdFire asks the DSP for the fault table: while a probe's callback is set, and for 2 s after a guard counted a fault.
 * The count is four bits that wrap, so a change is a new fault. The ColdFire looks in every frame, one block of the DSP apart. Exactly 16 faults (or a
 * multiple) between two looks read as none: that needs two blocks' worth of guards to fault inside one block, or 16 blocks without a look. Nothing is
 * lost for good: the next fault changes the count. */
/* */
#ifndef DL_ASK_H
#define DL_ASK_H

#define DL_ASK_FRAMES                                                                              \
    3000u /* 2 s of tables after a fault count rose: the runtime's watch reads once a second */

typedef struct DlAsk {
    unsigned int faults; /* the fault count of the last record, as its four bits say it */
    unsigned int frames; /* frames still to ask in after a fault */
} DlAsk;

/* Takes the status halfword of one reply record: a fault count that changed starts the 2 s. */
void dl_ask_observe(DlAsk *ask, unsigned int status);

/* Should this frame ask? `probe`: a module reads the table every block. */
int dl_ask_wanted(const DlAsk *ask, int probe);

/* A frame that asks went out. A frame that carries a chunk of a transfer has no room for the question and does not count. */
void dl_ask_sent(DlAsk *ask);

#endif
