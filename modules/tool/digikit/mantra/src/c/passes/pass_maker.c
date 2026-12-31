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

/* Gives the result of a script to its track or to the preview. */
static void deliver(const pass_request *request, int32_t status,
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
}

static void on_script_done(const pass_request *request, int32_t status,
                           const uint8_t steps[GENERATOR_MASK_BYTES])
{
    deliver(request, status, steps);
    pass_maker_run_next();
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

/* 1 with the steps when `g` is a C generator. */
static int make_at_once(const dk_generator_info *g, const pass_request *r,
                        uint8_t steps[GENERATOR_MASK_BYTES])
{
    if (!g || g->script)
        return 0;
    generators_make_steps(g, r->inputs.values, r->pass, r->inputs.length, r->track, steps);
    return 1;
}

int pass_maker_request(const pass_request *request, uint8_t steps[GENERATOR_MASK_BYTES])
{
    if (make_at_once(generators_find_id(request->inputs.generator), request, steps))
        return 1;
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

/* The next request to run: of a waiting track, else a missing pass of the preview. */
static int next_wanted(pass_request *out)
{
    const int32_t track = track_queue_next(&queue);
    is_preview_running = track < 0;
    if (is_preview_running)
        return pass_preview_next_missing(&preview, out);
    *out = waiting[track];
    return 1;
}

void pass_maker_run_next(void)
{
    pass_request wanted;
    /* A script that does not load ends here, without a job, so the next one can start. */
    while (script_runner_is_idle() && next_wanted(&wanted)) {
        const dk_generator_info *g = generators_find_id(wanted.inputs.generator);
        if (!g) { /* the script went after the request */
            pass_maker_cancel(wanted.track);
            pass_preview_init(&preview);
            continue;
        }
        const int32_t r = script_runner_start(g->script, &wanted);
        if (r == SCRIPT_RUNNER_LATER)
            return; /* a waiting track stays next */
        if (!is_preview_running)
            track_queue_finish_turn(&queue, wanted.track);
        if (r != 0)
            deliver(&wanted, r, 0);
    }
}

int pass_maker_preview(const pass_request *request, uint32_t end,
                       uint8_t steps[GENERATOR_MASK_BYTES])
{
    if (make_at_once(generators_find_id(request->inputs.generator), request, steps))
        return 1;
    pass_preview_request(&preview, request->track, &request->inputs, request->pass, end);
    return pass_preview_find(&preview, request->pass, steps);
}
