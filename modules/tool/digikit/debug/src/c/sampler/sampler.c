/* The owner of a sampler run: it alone takes and gives back the timer and the memory of the table. Commands run in the MIDI task and the tick
 * in the UI task, so a run is taken out of use with interrupts masked, by whoever gets there first. */
#include <dk/core/module.h>

#include "../irq-lock.h"
#include "sampler.h"

#define E_MSG (-50)
#define E_PROTO (-60)

static struct {
    const SamplerPorts *ports;
    SampleBank *banks; /* two, while a run is on; 0: no run */
    SampleWindow closed;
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
    run.rate = (uint16_t)rate;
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
    run.closed.taken = run.closed.idle = run.closed.handler = 0;
    run.closed.outside = run.closed.dropped = run.closed.rows = 0;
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

void sampler_tick(void)
{
    SampleBank *banks = 0;
    uint16_t sr;
    if (!run.banks)
        return;
    sr = irq_lock();
    if (run.ports->now() - run.seen >= SAMPLER_LEASE_BLOCKS)
        banks = detach(SAMPLER_LAPSED);
    irq_unlock(sr);
    give_back(banks);
}

/* A computer asks: the lease starts again, and a run whose timer somebody else changed ends. */
static void attend(void)
{
    SampleBank *banks = 0;
    uint16_t sr = irq_lock();
    run.seen = run.ports->now();
    if (run.banks && !pit1_held(&run.ports->pit))
        banks = detach(SAMPLER_LOST);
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
        return E_PROTO;
    if (run.banks) {
        set_rate(rate);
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
    if (body[0] > SAMPLER_OP_STATE)
        return E_PROTO;
    if (len != (body[0] == SAMPLER_OP_START ? 3u : 1u))
        return E_MSG;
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

/* End the running window: the other bank is emptied and becomes the active one with one store, so a sample is in one of the two. */
static void close_window(void)
{
    SampleBank *old = &run.banks[run.active];
    run.active ^= 1u;
    sample_bank_clear(&run.banks[run.active]);
    run.ports->shared->bank = &run.banks[run.active];
    run.closed = sample_bank_close(old, code_word);
    run.window++;
}

int32_t sampler_read(const uint8_t *body, uint8_t *out)
{
    uint32_t after = dk_bytes_get32(body);
    uint32_t first = ((uint32_t)body[4] << 8) | body[5];
    uint32_t i, n = 0;
    attend(); /* from here on the lease cannot end the run under the copy */
    if (first == 0u && run.window <= after && run.banks)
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
