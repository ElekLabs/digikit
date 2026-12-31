/* pass_queue: the passes that wait for a script run, one for each track. */
#ifndef PASS_QUEUE_H
#define PASS_QUEUE_H
#include "pass_request.h"

/* The tracks a request can name. */
#define PASS_QUEUE_TRACKS 16u

/* No track waits. Track 0 goes first. */
void pass_queue_init(void);

/* The request replaces the one the track has waiting.
 * A waiting request keeps its inputs; the caller drops a result from old inputs. */
void pass_queue_put(const pass_request *request);

/* The track waits no more. */
void pass_queue_cancel(uint32_t track);

/* The request of the next waiting track, in track number order after the last turn, or 0. */
const pass_request *pass_queue_next(void);

/* `track` had its turn: it waits no more, and the tracks after it go first. */
void pass_queue_finish_turn(uint32_t track);

#endif
