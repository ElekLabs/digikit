/* pass_maker: see pass_maker.h. */
#include "pass_maker.h"

#include "../generator/generators.h"
#include "pass_preview.h"
#include "script_runner.h"
#include "track_queue.h"

static track_queue queue;
/* The request of each track in `queue`. */
static pass_request waiting[PASS_MAKER_TRACKS];
static pass_preview preview;
static int is_preview_running;
static pass_made_fn *made_fn;
static current_steps_fn *current_fn;

static void on_script_done(const pass_request *request, int32_t status,
                           const uint8_t steps[GENERATOR_MASK_BYTES])
{
    if (!is_preview_running) {
        made_fn(request, status, steps);
    } else if (status == 0) {
        pass_preview_store(&preview, request, steps);
    } else {
        uint8_t current[GENERATOR_MASK_BYTES];
        current_fn(request->track, current);
        pass_preview_store(&preview, request, current);
    }
    pass_maker_run_next();
}

static void make_at_once(const pass_request *r, uint8_t steps[GENERATOR_MASK_BYTES])
{
    generators_make_steps(r->inputs.generator, r->inputs.values, r->pass, r->inputs.length,
                          r->track, steps);
}

void pass_maker_init(pass_made_fn *on_made, current_steps_fn *read_current)
{
    made_fn = on_made;
    current_fn = read_current;
    is_preview_running = 0;
    track_queue_init(&queue);
    pass_preview_init(&preview);
    script_runner_init(on_script_done);
}

int pass_maker_request(const pass_request *request, uint8_t steps[GENERATOR_MASK_BYTES])
{
    if (!request->inputs.generator->script) {
        make_at_once(request, steps);
        return 1;
    }
    if (request->track < PASS_MAKER_TRACKS) {
        waiting[request->track] = *request;
        track_queue_set_waiting(&queue, request->track, 1);
    }
    return 0;
}

void pass_maker_cancel(uint32_t track)
{
    track_queue_set_waiting(&queue, track, 0);
}

void pass_maker_run_next(void)
{
    if (!script_runner_is_idle())
        return;
    const int32_t track = track_queue_next(&queue);
    pass_request wanted;
    if (track >= 0) {
        is_preview_running = 0;
        /* A track whose run cannot start now stays next. */
        if (script_runner_start(&waiting[track]) == 0)
            track_queue_finish_turn(&queue, (uint32_t)track);
    } else if (pass_preview_next_missing(&preview, &wanted)) {
        is_preview_running = 1;
        (void)script_runner_start(&wanted);
    }
}

int pass_maker_preview(const pass_request *request, uint32_t end,
                       uint8_t steps[GENERATOR_MASK_BYTES])
{
    if (!request->inputs.generator->script) {
        make_at_once(request, steps);
        return 1;
    }
    pass_preview_request(&preview, request->track, &request->inputs, request->pass, end);
    return pass_preview_find(&preview, request->pass, steps);
}
