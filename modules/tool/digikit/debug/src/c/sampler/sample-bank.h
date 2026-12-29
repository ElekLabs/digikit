#ifndef DK_DEBUG_SAMPLE_BANK_H
#define DK_DEBUG_SAMPLE_BANK_H

#include <stdint.h>

/* One bank of the sampler: the counters of a window and a hash table from an interrupted address to its count. The interrupt handler writes this
 * layout (sampler-isr.s) while the bank is active, the owner after that. A free slot has address 0. */
#define SAMPLE_SLOTS 2048u
#define SAMPLE_PROBES 4u /* slots that one sample looks at before it is dropped */
#define SAMPLE_CAPACITY (SAMPLE_SLOTS + SAMPLE_PROBES - 1u) /* the last probes do not wrap */

typedef struct SampleSlot {
    uint32_t addr, count;
} SampleSlot;

typedef struct SampleBank {
    uint32_t taken, handler, dropped;
    SampleSlot slot[SAMPLE_CAPACITY];
    uint32_t rows; /* after a close: the rows at the front; every slot behind them is free */
} SampleBank;

/* A closed window. `idle` and `outside` samples are in no row; `rows` is the number of rows at the front of the table. */
typedef struct SampleWindow {
    uint32_t taken, idle, handler, outside, dropped, rows;
} SampleWindow;

/* Zero the whole bank: for new memory, once per run. */
void sample_bank_clear(SampleBank *bank);
/* Zero the counters and rows of a closed (or cleared) bank, so that the handler can write it again. It touches only those rows. */
void sample_bank_reuse(SampleBank *bank);
/* The close of a window, in pieces: it holds the MIDI task, so one step takes at most SAMPLE_CLOSE_STEP taken slots. It moves the rows of
 * a bank that is not written any more to the front, frees every other slot, and sorts out what the handler does not check: an address outside
 * RAM, or in a loop that only waits. `window` is complete after the last step. */
#define SAMPLE_CLOSE_STEP 300u

typedef struct SampleClose {
    SampleBank *bank; /* 0: no close runs */
    uint32_t next;    /* the first slot of the next step */
    SampleWindow window;
} SampleClose;

void sample_close_begin(SampleClose *close, SampleBank *bank);
/* 1: done, and `bank` is 0 again. `code` reads the 16-bit word at an address of RAM. */
int sample_close_step(SampleClose *close, uint32_t (*code)(uint32_t at));

#endif
