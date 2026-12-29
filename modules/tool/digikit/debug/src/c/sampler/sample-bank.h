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
} SampleBank;

/* A closed window. `idle` and `outside` samples are in no row; `rows` is the number of rows at the front of the table. */
typedef struct SampleWindow {
    uint32_t taken, idle, handler, outside, dropped, rows;
} SampleWindow;

void sample_bank_clear(SampleBank *bank);
/* Move the rows of a bank that is not written any more to the front, and sort out what the handler does not check: an address outside RAM, or
 * in a loop that only waits. `code` reads the 16-bit word at an address of RAM. */
SampleWindow sample_bank_close(SampleBank *bank, uint32_t (*code)(uint32_t at));

#endif
