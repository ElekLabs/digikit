/* track_queue: which waiting track is next: track number order, after the last one. */
#ifndef TRACK_QUEUE_H
#define TRACK_QUEUE_H
#include <stdint.h>

typedef struct track_queue {
    uint32_t waiting; /* bit t: track t */
    uint32_t last;    /* the track that had the last turn */
} track_queue;

/* No track waits. Track 0 goes first. */
void track_queue_init(track_queue *q);

/* `track` is 0 to 31. */
void track_queue_set_waiting(track_queue *q, uint32_t track, int waiting);

/* The next waiting track, or -1. */
int32_t track_queue_next(const track_queue *q);

/* `track` waits no more, and the tracks after it go first. */
void track_queue_finish_turn(track_queue *q, uint32_t track);

#endif
