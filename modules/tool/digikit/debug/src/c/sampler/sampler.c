/* The owner of a sampler run: it alone takes and gives back the timer and the memory of the table. Commands run in the MIDI task and the tick
 * in the UI task, so a run is taken out of use with interrupts masked, by whoever gets there first. */
#include <dk/core/module.h>

#include "../irq-lock.h"
#include "sampler.h"

static struct {
    const SamplerPorts *ports;
    SampleBank *banks;   /* two, while a run is on; 0: no run */
    SampleWindow closed; /* rows 0 while the next window is closed */
    SampleClose closing;
    Pit1Found found;
    uint32_t
        window; /* the last closed window; it counts on over runs, so a reader never takes a new window for one it has */
    uint32_t seen; /* when a computer last asked */
    uint16_t rate;
    uint8_t active, ended;
} run;

void sampler_setup(const SamplerPorts *ports)
{
    run.ports = ports;
}

static uint32_t code_word(uint32_t at)
{
    return run.ports->pit.read(at, 2);
}

/* The period of the timer: it counts 4125000 times a second (132 MHz through the prescaler 32). The variation is the largest 2^n - 1 at or
 * below an eighth of the period, so that the samples do not lock to the 10 ms tick and the mean stays the period. */
static void set_rate(uint32_t rate)
{
    uint32_t counts = 4125000u / rate, span = 1u;
    SamplerShared *shared = run.ports->shared;
    while (span * 2u <= counts / 8u)
        span *= 2u;
    shared->base = counts - 1u - span / 2u;
    shared->mask = span - 1u;
    shared->left = rate * SAMPLER_LAST_SECONDS;
    run.rate = (uint16_t)rate;
}

static void forget_window(void)
{
    run.closed.taken = run.closed.idle = run.closed.handler = 0;
    run.closed.outside = run.closed.dropped = run.closed.rows = 0;
}

/* Interrupts masked. Take the run out of use and answer its memory, for the caller to free when they are not. */
static SampleBank *detach(uint8_t why)
{
    SampleBank *banks = run.banks;
    if (!banks)
        return 0;
    pit1_release(&run.ports->pit, &run.found);
    run.ports->shared->bank = 0;
    run.banks = 0;
    run.closing.bank = 0;
    forget_window();
    run.ended = why;
    return banks;
}

static void give_back(SampleBank *banks)
{
    if (banks)
        run.ports->free(banks);
}

void sampler_stop(void)
{
    uint16_t sr = irq_lock();
    SampleBank *banks = detach(SAMPLER_OFF);
    run.ended = SAMPLER_OFF;
    irq_unlock(sr);
    give_back(banks);
}

/* Interrupts masked. A run that nothing asked for during the lease ends, whoever notices it first. */
static SampleBank *lapse(void)
{
    return run.banks && run.ports->now() - run.seen >= SAMPLER_LEASE_BLOCKS ? detach(SAMPLER_LAPSED)
                                                                            : 0;
}

void sampler_tick(void)
{
    SampleBank *banks;
    uint16_t sr;
    if (!run.banks)
        return;
    sr = irq_lock();
    banks = lapse();
    irq_unlock(sr);
    give_back(banks);
}

/* A computer asks: the lease starts again, and a run whose timer somebody else changed ends. */
static void attend(void)
{
    SampleBank *banks;
    uint16_t sr = irq_lock();
    banks = lapse();
    if (run.banks) {
        if (!pit1_held(&run.ports->pit))
            banks = detach(SAMPLER_LOST);
        else
            run.ports->shared->left = run.rate * SAMPLER_LAST_SECONDS;
    }
    run.seen = run.ports->now();
    irq_unlock(sr);
    give_back(banks);
}

static int32_t start(uint32_t rate)
{
    SamplerShared *shared = run.ports->shared;
    SampleBank *banks;
    uint16_t sr;
    int claimed;
    if (rate < SAMPLER_RATE_MIN || rate > SAMPLER_RATE_MAX)
        return SAMPLER_E_PROTO;
    if (run.banks) {
        sr = irq_lock(); /* the handler reads the base and the mask together */
        set_rate(rate);
        irq_unlock(sr);
        return 0;
    }
    banks = run.ports->alloc(2u * sizeof(SampleBank));
    if (!banks)
        return DK_E_NOMEM;
    sample_bank_clear(&banks[0]);
    sample_bank_clear(&banks[1]);
    sr = irq_lock();
    set_rate(rate);
    shared->random = run.ports->now() *
                     2654435761u; /* over the whole word: the handler draws from the high half */
    shared->bank = &banks[0];
    claimed = pit1_claim(&run.ports->pit, &run.found, (uint16_t)shared->base);
    if (claimed) {
        run.banks = banks;
        run.active = 0;
    } else {
        shared->bank = 0;
    }
    irq_unlock(sr);
    if (claimed)
        return 0;
    run.ports->free(banks);
    return DK_E_BUSY;
}

static int32_t state(uint8_t *out)
{
    return sampler_put_state(out, run.banks ? SAMPLER_RUNNING : run.ended,
                             run.banks ? run.rate : 0u, run.window);
}

int32_t sampler_command(const uint8_t *body, uint32_t len, uint8_t *out)
{
    int32_t bad = sampler_check(body, len);
    if (bad)
        return bad;
    attend();
    if (body[0] == SAMPLER_OP_START) {
        int32_t r = start(((uint32_t)body[1] << 8) | body[2]);
        if (r != 0)
            return r;
    } else if (body[0] == SAMPLER_OP_STOP) {
        sampler_stop();
    }
    return state(out);
}

/* One step of the end of the running window. The first step empties the other bank and makes it the active one with one store, so a sample
 * is in one of the two; the rows of the window before are gone then. The window counts when the last step is done. A step holds the MIDI task
 * for at most SAMPLE_CLOSE_STEP rows (sampler_handler.rs has the instructions). */
static void close_window(void)
{
    if (!run.closing.bank) {
        SampleBank *old = &run.banks[run.active];
        run.active ^= 1u;
        sample_bank_reuse(&run.banks[run.active]);
        run.ports->shared->bank = &run.banks[run.active];
        forget_window();
        sample_close_begin(&run.closing, old);
    }
    if (sample_close_step(&run.closing, code_word)) {
        run.closed = run.closing.window;
        run.window++;
    }
}

int32_t sampler_read(const uint8_t *body, uint8_t *out)
{
    uint32_t after = dk_bytes_get32(body);
    uint32_t first = ((uint32_t)body[4] << 8) | body[5];
    uint32_t i, n = 0;
    attend(); /* from here on the lease cannot end the run under the copy */
    /* A reader that has the newest window gets the next one. A number above it is from before a reload: it closes nothing. */
    if (first == 0u && run.banks && (run.closing.bank || run.window == after))
        close_window();
    state(out);
    sampler_put_counts(out, &run.closed, first);
    if (run.banks && first < run.closed.rows) {
        const SampleSlot *row = &run.banks[run.active ^ 1u].slot[first];
        n = run.closed.rows - first;
        if (n > SAMPLER_PAGE_ROWS)
            n = SAMPLER_PAGE_ROWS;
        for (i = 0; i < n; i++) {
            dk_bytes_put32(out + SAMPLER_PAGE_HEADER + 8u * i, row[i].addr);
            dk_bytes_put32(out + SAMPLER_PAGE_HEADER + 8u * i + 4u, row[i].count);
        }
    }
    return (int32_t)(SAMPLER_PAGE_HEADER + 8u * n);
}
