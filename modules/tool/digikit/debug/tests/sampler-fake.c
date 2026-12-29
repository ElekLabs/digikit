/* The device under the sampler on the host: PIT1, its interrupt controller and clock, the vector word, the interrupted code and the memory of
 * the table. `sample` stands for the interrupt handler (the handler itself runs on the ColdFire decoder, patchkit's sampler_handler.rs). */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "sampler/sampler.h"

#define VECTOR 0x40000338u
#define STOCK 0x40001252u
#define HANDLER 0x47000000u

static uint32_t vector = STOCK, pcsr, pmr = 0x83u, imrl = 0xffffffffu, icr, clock_off = 1u;
static uint32_t allocs, frees, no_memory, warnings;
static uint32_t idle_at;
static char writes[512];
static SamplerShared shared;
extern uint32_t dk_time_blocks(void);

static uint32_t read(uint32_t at, uint32_t bytes)
{
    (void)bytes;
    if (at == VECTOR)
        return vector;
    if (at == 0xfc084000u)
        return pcsr;
    if (at == 0xfc084002u)
        return pmr;
    if (at == 0xfc05000cu)
        return imrl;
    if (at == 0xfc05004eu)
        return icr;
    if (at == 0xfc040030u)
        return clock_off << 1;
    return at == idle_at ? 0x60feu : 0x4e71u;
}

static void note(const char *what, uint32_t value)
{
    size_t n = strlen(writes);
    snprintf(writes + n, sizeof writes - n, " %s=%x", what, (unsigned)value);
}

static void write(uint32_t at, uint32_t bytes, uint32_t value)
{
    (void)bytes;
    if (at == VECTOR)
        note("vector", vector = value);
    else if (at == 0xfc084000u) {
        note("pcsr", value);
        pcsr = value & ~4u; /* the flag clears by a written one */
    } else if (at == 0xfc084002u)
        note("pmr", pmr = value);
    else if (at == 0xfc05000cu)
        note("masked", ((imrl = value) >> 14) & 1u);
    else if (at == 0xfc05004eu)
        note("icr", icr = value);
    else if (at == 0xfc04002du)
        note("clockoff", clock_off = 0u);
    else if (at == 0xfc04002cu)
        note("clockoff", clock_off = 1u);
}

static void log_warning(const char *message, uint32_t value)
{
    (void)message;
    (void)value;
    warnings++;
}

static void *alloc(uint32_t bytes)
{
    if (no_memory)
        return NULL;
    allocs++;
    return memset(malloc(bytes), 0xa5, bytes);
}

static void release(void *block)
{
    frees++;
    free(block);
}

static const SamplerPorts ports = {
    .pit = {.read = read,
            .write = write,
            .log = log_warning,
            .vector = VECTOR,
            .stock = STOCK,
            .handler = HANDLER},
    .shared = &shared,
    .alloc = alloc,
    .free = release,
    .now = dk_time_blocks,
};

void sampler_init(void)
{
    sampler_setup(&ports);
}

/* Count `addr` `n` times, as the handler does. */
static void sample(uint32_t addr, int in_handler, uint32_t n)
{
    SampleBank *bank = shared.bank;
    uint32_t i;
    if (!bank)
        return;
    bank->taken += n;
    if (in_handler)
        bank->handler += n;
    for (i = 0; i < SAMPLE_CAPACITY && bank->slot[i].addr && bank->slot[i].addr != addr; i++)
        ;
    bank->slot[i].addr = addr;
    bank->slot[i].count += n;
}

int sampler_fake(const char *line)
{
    unsigned a, b, c;
    if (sscanf(line, "sample %x %u %u", &a, &b, &c) == 3) {
        sample(a, (int)b, c);
    } else if (sscanf(line, "many %u", &a) == 1) {
        while (a--)
            sample(0x40010000u + 2u * a, 0, 1u);
    } else if (!strncmp(line, "left", 4)) {
        printf("left %u\n", (unsigned)shared.left);
    } else if (sscanf(line, "idleat %x", &a) == 1) {
        idle_at = a;
    } else if (sscanf(line, "vector %x", &a) == 1) {
        vector = a;
    } else if (sscanf(line, "pcsr %x", &a) == 1) {
        pcsr = a;
    } else if (sscanf(line, "nomem %u", &a) == 1) {
        no_memory = a;
    } else if (!strncmp(line, "chip", 4)) {
        printf(
            "chip vector=%x pcsr=%x pmr=%x icr=%x masked=%u clockoff=%u blocks=%u warnings=%u bank=%d\n",
            (unsigned)vector, (unsigned)pcsr, (unsigned)pmr, (unsigned)icr,
            (unsigned)(imrl >> 14) & 1u, (unsigned)clock_off, (unsigned)(allocs - frees),
            (unsigned)warnings, shared.bank != NULL);
    } else if (!strncmp(line, "writes", 6)) {
        printf("writes%s\n", writes);
        writes[0] = 0;
    } else {
        return 0;
    }
    return 1;
}
