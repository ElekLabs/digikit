/* Host test of pass_queue: who is next. */
#undef NDEBUG
#include <assert.h>

#include "fakes/fake-jobs.h"
#include "fakes/fake-log.h"

#include "passes/pass_queue.h"

static void put(uint32_t track, uint32_t pass)
{
    const pass_request r = {.track = track, .pass = pass};
    pass_queue_put(&r);
}

static int32_t take_turn(void)
{
    const pass_request *next = pass_queue_next();
    if (!next)
        return -1;
    const int32_t track = (int32_t)next->track;
    pass_queue_finish_turn((uint32_t)track);
    return track;
}

static void the_queue_gives_each_waiting_track_one_turn_in_track_number_order(void)
{
    pass_queue_init();
    assert(!pass_queue_next());
    put(9, 1);
    put(2, 1);
    put(2, 2);
    assert(pass_queue_next()->pass == 2 && "the newer request of the track");
    assert(take_turn() == 2);
    put(2, 3); /* waiting again at once: the others go first */
    assert(take_turn() == 9 && take_turn() == 2);
    put(5, 1);
    pass_queue_cancel(5);
    assert(take_turn() == -1);
}

int main(void)
{
    the_queue_gives_each_waiting_track_one_turn_in_track_number_order();
    return 0;
}
