#include "sample-bank.h"

/* The RAM that code runs from, less the words that the idle test reads around an address. */
#define RAM_FIRST 0x40000006u
#define RAM_END 0x47fffff8u

/* `bra.s` to itself: the end of the firmware's boot thread. */
#define BRANCH_TO_SELF 0x60feu
/* `addq.l #1,(xxx).l` and the `bra.s` back to it: the counting idle loop of core/health. */
#define COUNT_UP 0x52b9u
#define BACK_TO_COUNT 0x60f8u

/* Whether an address is in a loop that only waits for an interrupt, told by its code: no task and no firmware address is needed. */
static int is_idle_loop(uint32_t pc, uint32_t (*code)(uint32_t))
{
    uint32_t word = code(pc);
    if (word == BRANCH_TO_SELF)
        return 1;
    if (word == COUNT_UP)
        return code(pc + 6u) == BACK_TO_COUNT;
    return word == BACK_TO_COUNT && code(pc - 6u) == COUNT_UP;
}

static void reset_counters(SampleBank *bank)
{
    bank->taken = 0;
    bank->handler = 0;
    bank->dropped = 0;
    bank->rows = 0;
}

static void free_slot(SampleSlot *slot)
{
    slot->addr = 0;
    slot->count = 0;
}

void sample_bank_clear(SampleBank *bank)
{
    uint32_t i;
    reset_counters(bank);
    for (i = 0; i < SAMPLE_CAPACITY; i++)
        free_slot(&bank->slot[i]);
}

void sample_bank_reuse(SampleBank *bank)
{
    uint32_t i;
    for (i = 0; i < bank->rows; i++)
        free_slot(&bank->slot[i]);
    reset_counters(bank);
}

void sample_close_begin(SampleClose *close, SampleBank *bank)
{
    close->bank = bank;
    close->next = 0;
    close->window.taken = bank->taken;
    close->window.handler = bank->handler;
    close->window.dropped = bank->dropped;
    close->window.idle = 0;
    close->window.outside = 0;
    close->window.rows = 0;
}

/* A slot that holds no row is freed here, so that the next use of the bank clears its rows only. */
int sample_close_step(SampleClose *close, uint32_t (*code)(uint32_t))
{
    SampleBank *bank = close->bank;
    SampleWindow *w = &close->window;
    uint32_t i, left = SAMPLE_CLOSE_STEP;
    for (i = close->next; i < SAMPLE_CAPACITY; i++) {
        uint32_t addr = bank->slot[i].addr, count;
        if (addr == 0u)
            continue;
        if (left-- == 0u) {
            close->next = i;
            return 0;
        }
        count = bank->slot[i].count;
        free_slot(&bank->slot[i]);
        if (addr < RAM_FIRST || addr >= RAM_END) {
            w->outside += count;
        } else if (is_idle_loop(addr, code)) {
            w->idle += count;
        } else {
            bank->slot[w->rows].addr = addr;
            bank->slot[w->rows++].count = count;
        }
    }
    bank->rows = w->rows;
    close->bank = 0;
    return 1;
}
