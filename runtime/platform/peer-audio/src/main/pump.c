#include "pump.h"

static PumpChunk ring[PUMP_SLOTS];
static volatile uint32_t
    head; /* the task's: the next slot to queue (counts up; the slot is head % PUMP_SLOTS) */
static volatile uint32_t tail; /* the interrupt's: the next slot to post */

/* The interrupt's count of its own calls: the module's only clock (the object is linked into the patched image, which has no runtime import for time). */
static volatile uint32_t blocks;

uint32_t peer_audio_blocks(void)
{
    return blocks;
}

#define BARRIER() __asm__ volatile("" ::: "memory")

PumpChunk *pump_begin(void)
{
    if (head - tail >= PUMP_SLOTS)
        return 0;
    return &ring[head % PUMP_SLOTS];
}

void pump_commit(PumpChunk *slot, uint32_t bank, uint32_t token, uint32_t offset, uint32_t frames)
{
    slot->bank = bank;
    slot->token = token;
    slot->offset = offset;
    slot->frames = frames;
    BARRIER(); /* the slot is whole before the interrupt can see it */
    head = head + 1;
}

bool pump_holds(uint32_t bank)
{
    for (uint32_t i = tail; i != head; ++i)
        if (ring[i % PUMP_SLOTS].bank == bank)
            return true;
    return false;
}

void pump_cancel(uint32_t bank)
{
    for (uint32_t i = tail; i != head; ++i)
        if (ring[i % PUMP_SLOTS].bank == bank)
            ring[i % PUMP_SLOTS].bank = 0;
}

void pump_drop_type(uint32_t type)
{
    for (uint32_t i = tail; i != head; ++i)
        if (ring[i % PUMP_SLOTS].bank >> 16 == type)
            ring[i % PUMP_SLOTS].bank = 0;
}

void peer_audio_pump(void)
{
    blocks = blocks + 1;
    uint32_t t = tail;
    uint32_t h = head;
    /* skip what the task cancelled */
    while (t != h && ring[t % PUMP_SLOTS].bank == 0)
        ++t;
    if (t != tail) {
        tail = t;
        BARRIER();
    }
    if (t == h)
        return;
    const PumpChunk *c = &ring[t % PUMP_SLOTS];
    PeerAudioRequest request = {PEER_AUDIO_POOL_WRITE, c->bank, c->token, c->offset, c->frames};
    if (peer_audio_send_chunk(&request, c->pcm))
        tail = t + 1;
}
