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

void sample_bank_clear(SampleBank *bank)
{
    uint32_t i;
    bank->taken = 0;
    bank->handler = 0;
    bank->dropped = 0;
    for (i = 0; i < SAMPLE_CAPACITY; i++) {
        bank->slot[i].addr = 0;
        bank->slot[i].count = 0;
    }
}

SampleWindow sample_bank_close(SampleBank *bank, uint32_t (*code)(uint32_t))
{
    SampleWindow w = {bank->taken, 0, bank->handler, 0, bank->dropped, 0};
    uint32_t i;
    for (i = 0; i < SAMPLE_CAPACITY; i++) {
        SampleSlot s = bank->slot[i];
        if (s.addr == 0u)
            continue;
        if (s.addr < RAM_FIRST || s.addr >= RAM_END)
            w.outside += s.count;
        else if (is_idle_loop(s.addr, code))
            w.idle += s.count;
        else
            bank->slot[w.rows++] = s;
    }
    return w;
}
