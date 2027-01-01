/* The DSP's block count, rebuilt from the few bits of it in each reply record ([dsp.reply] `status`, docs/findings/257). */
#ifndef DL_BEAT_H
#define DL_BEAT_H

typedef struct DlBeat {
    unsigned int
        blocks; /* the count; it goes back by one when a stopped DSP's two records alternate */
    unsigned int last; /* the bits of the last record */
    unsigned int seen; /* 1 once a record carried anything of ours */
} DlBeat;

/* Takes the status halfword of one reply record. Call once a block. */
void dl_beat_observe(DlBeat *beat, unsigned int status);

#endif
