/* Host test of track_queue: who is next. */
#undef NDEBUG
#include <assert.h>

#include "fakes/fake-jobs.h"
#include "fakes/fake-log.h"

#include "passes/track_queue.h"

static int32_t take_turn(track_queue *s)
{
    const int32_t track = track_queue_next(s);
    if (track >= 0)
        track_queue_finish_turn(s, (uint32_t)track);
    return track;
}

static void the_queue_gives_each_waiting_track_one_turn_in_track_number_order(void)
{
    track_queue s;
    track_queue_init(&s);
    assert(track_queue_next(&s) == -1);
    track_queue_set_waiting(&s, 9, 1);
    track_queue_set_waiting(&s, 2, 1);
    track_queue_set_waiting(&s, 2, 1);
    assert(track_queue_next(&s) == 2 && take_turn(&s) == 2);
    track_queue_set_waiting(&s, 2, 1); /* waiting again at once: the others go first */
    assert(take_turn(&s) == 9 && take_turn(&s) == 2);
    track_queue_set_waiting(&s, 5, 1);
    track_queue_set_waiting(&s, 5, 0);
    assert(take_turn(&s) == -1);
}

int main(void)
{
    the_queue_gives_each_waiting_track_one_turn_in_track_number_order();
    return 0;
}
