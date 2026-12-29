#ifndef DK_DEBUG_SAMPLER_H
#define DK_DEBUG_SAMPLER_H

#include <dk/core/bytes.h>
#include <stdint.h>

#include "pit1.h"
#include "sample-bank.h"

/* The sampling profiler of the main processor. Off until a computer starts it; while off it reads and writes nothing. It is part of
 * PROFILE_STATE (ops 5 to 7) and PROFILE_READ (a body of 6 bytes). The layouts are in the README of the module.
 *
 * sampler.c is the owner of a run (Digitakt II and Digitone II), sampler-none.c answers "not available" (Syntakt, where PIT1 configures the
 * FPGA). */
enum { SAMPLER_OP_START = 5, SAMPLER_OP_STOP = 6, SAMPLER_OP_STATE = 7 };
enum { SAMPLER_OFF, SAMPLER_RUNNING, SAMPLER_LAPSED, SAMPLER_LOST, SAMPLER_UNAVAILABLE };

#define SAMPLER_E_MSG (-50)   /* a body of the wrong length */
#define SAMPLER_E_PROTO (-60) /* an operation or a value that the sampler does not have */

#define SAMPLER_VERSION 1u
#define SAMPLER_RATE_MIN 100u
#define SAMPLER_RATE_MAX 4000u
#define SAMPLER_STATE_LEN 8u /* u8 version, u8 state, u16 rate, u32 the last closed window */
#define SAMPLER_PAGE_HEADER                                                                        \
    32u /* the state, u32 taken, idle, handler, outside, dropped, u16 rows, u16 first row */
#define SAMPLER_PAGE_ROWS 105u /* rows of u32 address, u32 count in a reply of 879 bytes */
#define SAMPLER_LEASE_BLOCKS (5u * 1500u) /* a run ends when nothing asks for this long */
/* The handler stops the timer after this many seconds of samples with nobody asking: for a UI task that no longer runs the lease. */
#define SAMPLER_LAST_SECONDS 6u

/* What the owner and the interrupt handler share. The handler reads these words, writes `random` and `left`, and counts into the bank. */
typedef struct SamplerShared {
    SampleBank *volatile bank; /* 0: no run; the handler then takes no sample */
    uint32_t random;           /* the state of the period's variation */
    uint32_t mask, base;       /* the modulus of the next period: base + (random & mask) */
    uint32_t left;             /* samples until the handler stops the timer */
} SamplerShared;

typedef struct SamplerPorts {
    Pit1Port pit;
    SamplerShared *shared;
    void *(*alloc)(uint32_t bytes);
    void (*free)(void *block);
    uint32_t (*now)(void); /* blocks, 1500 a second */
} SamplerPorts;

/* The owner over these ports (a host test gives fakes). */
void sampler_setup(const SamplerPorts *ports);
/* The owner over the device (init). */
void sampler_init(void);
/* PROFILE_STATE ops 5 to 7. */
int32_t sampler_command(const uint8_t *body, uint32_t len, uint8_t *out);
/* PROFILE_READ with a body of 6 bytes: u32 the newest window the reader has whole, u16 first row. */
int32_t sampler_read(const uint8_t *body, uint8_t *out);
/* Once per UI pass: end a run that nothing reads. */
void sampler_tick(void);
/* Stop the run; with none this writes nothing. */
void sampler_stop(void);

/* Whether a body of PROFILE_STATE is a sampler operation of the right length. */
static inline int32_t sampler_check(const uint8_t *body, uint32_t len)
{
    if (body[0] > SAMPLER_OP_STATE)
        return SAMPLER_E_PROTO;
    return len == (body[0] == SAMPLER_OP_START ? 3u : 1u) ? 0 : SAMPLER_E_MSG;
}

static inline void sampler_put16(uint8_t *out, uint32_t value)
{
    out[0] = (uint8_t)(value >> 8);
    out[1] = (uint8_t)value;
}

static inline int32_t sampler_put_state(uint8_t *out, uint32_t state, uint32_t rate,
                                        uint32_t window)
{
    out[0] = SAMPLER_VERSION;
    out[1] = (uint8_t)state;
    sampler_put16(out + 2, rate);
    dk_bytes_put32(out + 4, window);
    return SAMPLER_STATE_LEN;
}

static inline void sampler_put_counts(uint8_t *out, const SampleWindow *w, uint32_t first)
{
    dk_bytes_put32(out + 8, w->taken);
    dk_bytes_put32(out + 12, w->idle);
    dk_bytes_put32(out + 16, w->handler);
    dk_bytes_put32(out + 20, w->outside);
    dk_bytes_put32(out + 24, w->dropped);
    sampler_put16(out + 28, w->rows);
    sampler_put16(out + 30, first);
}

#endif
