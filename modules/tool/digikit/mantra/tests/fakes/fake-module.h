/* The whole module over the fake services, and what a user and the firmware do to it.
 * Include it once in a driver that links src/c. */
#ifndef FAKE_MODULE_H
#define FAKE_MODULE_H
#include "fake-settings.h"

#include "fake-jobs.h"
#include "fake-sequencer.h"

#include "generator/script_store.h"
#include "mantra.h"
#include "passes/pass_maker.h"
#include "settings/track_settings.h"

static inline void reset(void)
{
    fake_settings_reset();
    script_store_init();
    /* an earlier boot left these settings */
    track_settings_init(&fake_settings, TRACKS);
    fake_sequencer_reset();
    fake_jobs_reset();
}

static inline void load(void)
{
    assert(mantra_start((dk_module_ctx *)1) == DK_OK);
    assert(pass_fn && "the module hears the passes of its tracks");
}

/* The UI task ticks the module. A posted job runs before the next tick. */
static inline void ui_ticks(uint32_t n)
{
    for (uint32_t i = 0; i < n; ++i) {
        mantra_tick();
        run_job();
    }
}

/* Runs the scripts that wait, to their ends. */
static inline void run_scripts(void)
{
    pass_maker_run_next();
    while (job_step)
        run_job();
}

static inline void sync_now(void)
{
    mantra_sync();
    run_scripts();
}

/* The user sets `track` on or off with `generator` and its first param. */
static inline void set_track(uint32_t track, uint32_t on, const char *generator, int32_t density)
{
    const int32_t values[1] = {density};
    track_set_result r;
    assert(track_settings_set(track, on, script_store_find_name(generator), values, 1,
                              track_settings_track_revision(track), &r) == DK_OK);
}

/* The steps of the fake script for `density` when it reads no trigs. */
static inline void expected(int32_t density, uint32_t pass, uint32_t length,
                            uint8_t out[GENERATOR_MASK_BYTES])
{
    memset(out, 0, GENERATOR_MASK_BYTES);
    out[0] = (uint8_t)(density >= 8 ? 0xff : (1 << density) - 1);
    out[1] = (uint8_t)pass;
    step_mask_play_past_length(length, out);
}

/* The sequencer's pass event (pass << 4 | track). */
static inline void send_pass_event(uint32_t pass, uint32_t track)
{
    pass_fn(pass_arg, pass << 4 | track);
}

/* The pass event, with the script that it asks for run. */
static inline void pass_now(uint32_t pass, uint32_t track)
{
    send_pass_event(pass, track);
    run_scripts();
}

/* A preview, as the query gets it. */
static inline int32_t preview_of(uint32_t track, uint32_t passes, uint32_t *first, uint32_t *length,
                                 uint8_t *masks, uint32_t stride)
{
    mantra_preview_info got;
    const int32_t r = mantra_preview_steps(track, passes, &got, masks, stride);
    *first = got.first;
    *length = got.length;
    return r;
}

/* The fake script's steps: byte 0 has the trigs it picked, byte 1 the pass number. */
static inline void assert_mask(const uint8_t mask[GENERATOR_MASK_BYTES], uint32_t steps,
                               uint32_t pass)
{
    assert(mask[0] == steps && mask[1] == pass);
}

#endif
