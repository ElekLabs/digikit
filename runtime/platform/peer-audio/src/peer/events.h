#ifndef DK_PEER_AUDIO_EVENTS_H
#define DK_PEER_AUDIO_EVENTS_H

/* The receiver's side of the peer events (wire.h "peer events"): the boot steps 5 and 6 and the ring. Header-only, part of frame.c's translation unit like host_body.h
 * (the receiver is one copied section). The boot steps 1 to 4 are written by entry.s. */

#include "host.h"

/* One word of the boot record: the detail first, then the step, so that a reader that sees a step also sees its detail. Always written (once for each boot). */
static PEER_TEXT inline void peer_boot_step(volatile PeerAudioEvents *events, uint32_t step,
                                             uint32_t detail)
{
    events->detail[step - 1] = detail;
    events->step = step;
}

/* A record of the ring: only while MAIN has set `enable` (a log sink listens); with it clear this is one load. The record goes in before the head moves, so
 * a drain that sees the head sees the record. */
static PEER_TEXT inline void peer_event(volatile PeerAudioEvents *events, uint32_t code, uint32_t a,
                                         uint32_t b, uint32_t c)
{
    if (!events->enable)
        return;
    uint32_t head = events->head;
    volatile PeerEventRecord *record = &events->ring[head & (PEER_EVENT_SLOTS - 1)];
    record->code = code;
    record->arg[0] = a;
    record->arg[1] = b;
    record->arg[2] = c;
    events->head = head + 1;
}

#endif
