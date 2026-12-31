/* mantra: see mantra.h. */
#include "mantra.h"

#include <dk/platform/settings.h>
#include <dk/platform/trig_edit.h>
#include <dk/runtime/gen/imports.h>

#include "generator/generators.h"
#include "generator/script_reader.h"
#include "passes/pass_maker.h"
#include "settings/track_settings.h"
#include "track/mantra_track.h"
#include "track/track_reader.h"

#define TRACKS 16u
#define EVENT_TRACK_BITS 4u

static dk_sequencer *sequencer;
static uint32_t track_count;
static mantra_track tracks[TRACKS];

static mantra_track *track_at(uint32_t track)
{
    return track < track_count ? &tracks[track] : 0;
}

/* 1 when the track is on and this build has its generator. */
static int read_enabled(uint32_t track, track_setting *s)
{
    track_settings_read(track, s);
    return s->on && s->generator;
}

/* 0 when the length, or the trigs that the generator reads, are unknown now. */
static int read_inputs(uint32_t track, const track_setting *s, uint32_t length, pass_inputs *inputs)
{
    if (!length)
        return 0;
    *inputs = (pass_inputs){.generator = generators_id(s->generator), .length = length};
    for (uint32_t i = 0; i < GENERATOR_MAX_PARAMS; ++i)
        inputs->values[i] = s->values[i];
    return !generators_reads_trigs(s->generator) || track_reader_trigs(track, inputs->trigs);
}

/* Asks for the outdated passes. A C generator's steps are sent at once. */
static void request_passes(uint32_t track, const pass_inputs *inputs)
{
    mantra_track *t = &tracks[track];
    pass_slot slots[PASS_SLOTS];
    const uint32_t n = mantra_track_outdated_slots(t, inputs, slots);
    for (uint32_t i = 0; i < n; ++i) {
        const pass_request request = {*inputs, track, mantra_track_pass_number(t, slots[i]),
                                      slots[i]};
        uint8_t steps[GENERATOR_MASK_BYTES];
        if (!pass_maker_request(&request, steps))
            return; /* A script: one pass of a track waits at a time. */
        mantra_track_send_steps(t, sequencer, request.slot, inputs, steps);
    }
}

static void update_track(uint32_t track)
{
    mantra_track *t = &tracks[track];
    track_setting s;
    pass_inputs inputs;
    pass_maker_cancel(track);
    if (!read_enabled(track, &s)) {
        mantra_track_stop(t, sequencer);
        return;
    }
    if (!mantra_track_is_active(t) && mantra_track_claim(t, sequencer) != DK_OK)
        return;
    if (read_inputs(track, &s, track_reader_length(track), &inputs))
        request_passes(track, &inputs);
}

/* A job made a pass. It is dropped when the track, its inputs or the pass number changed. */
static void on_script_steps(const pass_request *request, int32_t status,
                            const uint8_t steps[GENERATOR_MASK_BYTES])
{
    const uint32_t track = request->track;
    mantra_track *t = &tracks[track];
    track_setting s;
    pass_inputs latest;
    if (mantra_track_is_active(t) && read_enabled(track, &s) &&
        read_inputs(track, &s, track_reader_length(track), &latest) &&
        pass_inputs_equal(&latest, &request->inputs) &&
        mantra_track_pass_number(t, request->slot) == request->pass) {
        if (status != 0)
            mantra_track_script_failed(t, request->slot, &request->inputs, status);
        else
            mantra_track_send_steps(t, sequencer, request->slot, &request->inputs, steps);
    }
    update_track(track);
}

static void read_current_steps(uint32_t track, uint8_t out[GENERATOR_MASK_BYTES])
{
    uint32_t pass;
    (void)mantra_current_steps(track, &pass, out);
}

/* The sequencer's pass event: pass << 4 | track. */
static void on_pass(void *arg, uint32_t event)
{
    (void)arg;
    const uint32_t track = event & ((1u << EVENT_TRACK_BITS) - 1u);
    mantra_track *t = track_at(track);
    track_setting s;
    if (!t || !mantra_track_is_active(t) || !read_enabled(track, &s))
        return;
    mantra_track_start_pass(t, event >> EVENT_TRACK_BITS);
    update_track(track);
}

int32_t mantra_start(dk_module_ctx *ctx)
{
    dk_settings *settings = 0;
    int32_t r = dk_settings_open(ctx, &settings);
    if (r != DK_OK)
        return r;
    dk_files *files = 0;
    r = dk_files_open(ctx, &files);
    if (r != DK_OK)
        return r;
    r = dk_sequencer_open(ctx, &sequencer);
    if (r != DK_OK)
        return r;
    const uint32_t device_tracks = (uint32_t)dk_device_track_count();
    track_count = device_tracks < TRACKS ? device_tracks : TRACKS;
    for (uint32_t t = 0; t < TRACKS; ++t)
        mantra_track_init(&tracks[t], t);
    track_settings_init(settings, track_count);
    track_reader_init(sequencer);
    script_reader_init(files);
    pass_maker_init(on_script_steps, read_current_steps);
    return dk_sequencer_on_pass(sequencer, on_pass, 0);
}

void mantra_sync(void)
{
    for (uint32_t track = 0; track < track_count; ++track)
        update_track(track);
}

void mantra_tick(void)
{
    script_reader_step();
    mantra_sync();
    pass_maker_run_next();
}

uint32_t mantra_active_tracks(void)
{
    uint32_t bits = 0;
    for (uint32_t track = 0; track < track_count; ++track)
        bits |= (uint32_t)mantra_track_is_active(&tracks[track]) << track;
    return bits;
}

uint32_t mantra_taken_tracks(void)
{
    uint32_t bits = 0;
    for (uint32_t track = 0; track < track_count; ++track)
        bits |= (uint32_t)mantra_track_is_taken(&tracks[track]) << track;
    return bits;
}

int mantra_current_steps(uint32_t track, uint32_t *pass, uint8_t mask[GENERATOR_MASK_BYTES])
{
    const mantra_track *t = track_at(track);
    if (!t) {
        generators_all_steps(mask);
        return 0;
    }
    return mantra_track_current_steps(t, track_reader_is_stopped(track), pass, mask);
}

int32_t mantra_position(uint32_t track)
{
    return track_at(track) ? track_reader_position(track) : -1;
}

int32_t mantra_pattern_page(void)
{
    return track_reader_pattern_page();
}

int32_t mantra_freeze(uint32_t track)
{
    const mantra_track *t = track_at(track);
    if (!t || !mantra_track_is_active(t))
        return DK_E_NOT_FOUND;
    return dk_sequencer_freeze_rests(sequencer, track);
}

uint32_t mantra_voice_track_length(uint32_t track)
{
    return track_at(track) ? track_reader_length(track) : 0;
}

int mantra_voice_track_trigs(uint32_t track, uint8_t out[GENERATOR_MASK_BYTES])
{
    return track_at(track) ? track_reader_trigs(track, out) : 0;
}

uint32_t mantra_voice_track_count(void)
{
    return track_count;
}

int32_t mantra_preview_steps(uint32_t track, uint32_t passes, mantra_preview_info *out,
                             uint8_t *masks, uint32_t stride)
{
    const mantra_track *t = track_at(track);
    track_setting s;
    pass_inputs inputs;
    *out = (mantra_preview_info){0};
    if (!t || passes < 1u || passes > MANTRA_PREVIEW_MAX)
        return DK_E_RANGE;
    out->length = track_reader_length(track);
    if (!read_enabled(track, &s))
        return DK_E_NOT_FOUND;
    if (!read_inputs(track, &s, out->length, &inputs))
        return DK_E_BUSY;
    const int stopped = track_reader_is_stopped(track);
    out->first = mantra_track_current_pass(t, stopped);
    for (uint32_t i = 0; i < passes; ++i, ++out->count) {
        uint8_t *mask = masks + i * stride;
        const pass_request request = {.inputs = inputs, .track = track, .pass = out->first + i};
        if (!mantra_track_ready_steps(t, &inputs, stopped, i, mask) &&
            !pass_maker_preview(&request, out->first + passes, mask))
            break;
    }
    return DK_OK;
}
