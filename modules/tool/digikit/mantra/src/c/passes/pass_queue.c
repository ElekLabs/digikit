/* pass_queue: see pass_queue.h. */
#include "pass_queue.h"

static pass_request requests[PASS_QUEUE_TRACKS];
static uint32_t waiting; /* bit t: track t */
static uint32_t last;    /* the track that had the last turn */

void pass_queue_init(void)
{
    waiting = 0;
    last = PASS_QUEUE_TRACKS - 1u;
}

void pass_queue_put(const pass_request *request)
{
    if (request->track >= PASS_QUEUE_TRACKS)
        return;
    requests[request->track] = *request;
    waiting |= 1u << request->track;
}

void pass_queue_cancel(uint32_t track)
{
    if (track < PASS_QUEUE_TRACKS)
        waiting &= ~(1u << track);
}

const pass_request *pass_queue_next(void)
{
    for (uint32_t i = 1; i <= PASS_QUEUE_TRACKS; ++i) {
        const uint32_t track = (last + i) % PASS_QUEUE_TRACKS;
        if (waiting >> track & 1u)
            return &requests[track];
    }
    return 0;
}

void pass_queue_finish_turn(uint32_t track)
{
    pass_queue_cancel(track);
    if (track < PASS_QUEUE_TRACKS)
        last = track;
}
