/* core/voice-pool: the note list of a step (out/runs/note-list). The pattern's note pool keeps a linked list of 6-byte entries {track, step, note,
   velocity, length, micro} per (track, step); a list is read and written as 4-byte elements {note, velocity, length, micro}. Element 0 holds the
   absolute note (NOT1), the others 0x40 + semitones from it, 0xff none (a stock trig pads to four). Velocity and length 0xff (any byte with bit 7)
   take the track's value. Every element carries element 0's micro timing: the loader sorts a list by micro (signed), so another value would put that
   element first and read its relative note as the absolute one. */
#ifndef VOICE_POOL_NOTES_H
#define VOICE_POOL_NOTES_H
#include <stdint.h>

#define NL_MAX 16  /* notes a trig holds */
#define NL_STOCK 4 /* elements of a stock trig */
#define NL_READ 32 /* elements read at most (a longer list is cut on the next write) */
#define NL_NONE 0xff
#define NL_REL 0x40 /* the relative note of element 1.. is NL_REL + semitones */

typedef struct {
    uint8_t note;
    uint8_t vel;
    uint8_t len;
    uint8_t micro;
} nl_elem;

/* The pool's offsets (the pattern + 0x6a50). */
#define NL_HEAD 0xc000  /* s16 per (track, step): 128 t + s */
#define NL_LINK 0xd000  /* s16 per entry */
#define NL_FREE 0x11000 /* bit per entry, set = free */
#define NL_ENTRIES 0x2000

/* Counters the device test reads: notes added, notes dropped at NL_MAX, notes dropped for want of pool entries, lengths set on one note. */
extern uint32_t vp_nl_stats[4];

uint8_t *nl_pool(void *track);
uint32_t nl_track(void *track);
uint32_t nl_read(void *track, int32_t step, nl_elem *out, uint32_t max);
int nl_write(void *track, int32_t step, const nl_elem *e, uint32_t n);
void nl_add(void *track, int32_t step, nl_elem *l, uint32_t n, int32_t note, int32_t vel);
int nl_set_len(void *track, int32_t step, int32_t note, int32_t len);

#endif
