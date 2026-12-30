/* track_queue: see track_queue.h. */
#include "track_queue.h"

#define TRACK_BITS 32u

void track_queue_init(track_queue *q)
{
    q->waiting = 0;
    q->last = TRACK_BITS - 1u;
}

void track_queue_set_waiting(track_queue *q, uint32_t track, int waiting)
{
    if (track >= TRACK_BITS)
        return;
    if (waiting)
        q->waiting |= 1u << track;
    else
        q->waiting &= ~(1u << track);
}

int32_t track_queue_next(const track_queue *q)
{
    for (uint32_t i = 1; i <= TRACK_BITS; ++i) {
        const uint32_t track = (q->last + i) % TRACK_BITS;
        if (q->waiting >> track & 1u)
            return (int32_t)track;
    }
    return -1;
}

void track_queue_finish_turn(track_queue *q, uint32_t track)
{
    track_queue_set_waiting(q, track, 0);
    if (track < TRACK_BITS)
        q->last = track;
}
