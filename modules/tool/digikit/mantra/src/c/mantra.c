/* mantra: see mantra.h. */
#include "mantra.h"

#include <dk/platform/settings.h>
#include <dk/platform/trig_edit.h>
#include <dk/runtime/gen/imports.h>

#include "generator/script_reader.h"
#include "generator/script_store.h"
#include "passes/script_runner.h"
#include "settings/track_settings.h"
#include "track/mantra_track.h"
#include "track/track_reader.h"

#define TRACKS 16u
#define EVENT_TRACK_BITS 4u

static dk_sequencer *sequencer;
static uint32_t track_count;
static mantra_track tracks[TRACKS];
static uint32_t last_track; /* the last one that had the turn to run a script */

static mantra_track *track_at(uint32_t track)
{
    return track < track_count ? &tracks[track] : 0;
}

/* 1 when the track is on and has its script. */
static int read_enabled(uint32_t track, track_setting *s)
{
    track_settings_read(track, s);
    return s->on && s->generator;
}

/* 0 when the length, or the trigs that the script reads, are unknown now. */
static int read_inputs(uint32_t track, const track_setting *s, uint32_t length, pass_inputs *inputs)
{
    if (!length)
        return 0;
    *inputs = (pass_inputs){.script_hash = s->generator->script_hash, .length = length};
    for (uint32_t i = 0; i < SCRIPT_PARAMS_MAX; ++i)
        inputs->values[i] = s->values[i];
    return !s->generator->declared.reads_trigs || track_reader_trigs(track, inputs->trigs);
}

static void set_previous(const mantra_track *t, pass_slot slot, const track_setting *s,
                         pass_inputs *inputs)
{
    if (s->generator->declared.reads_previous)
        mantra_track_previous(t, slot, inputs->script_hash, inputs->previous);
}

/* 1 and the pass that the track needs now. */
static int needed_pass(uint32_t track, const track_setting *s, pass_request *out)
{
    const mantra_track *t = &tracks[track];
    pass_inputs inputs;
    if (!mantra_track_is_active(t) || !read_inputs(track, s, track_reader_length(track), &inputs))
        return 0;
    for (uint32_t i = 0; i < PASS_SLOTS; ++i) {
        const pass_slot slot = mantra_track_slot_in_turn(t, i);
        set_previous(t, slot, s, &inputs);
        if (mantra_track_is_outdated(t, slot, &inputs)) {
            *out = (pass_request){inputs, track, mantra_track_pass_number(t, slot)};
            return 1;
        }
    }
    return 0;
}

static pass_slot slot_of(const pass_request *request)
{
    return request->pass ? NEXT_PASS : FIRST_PASS;
}

/* Starts the script of the pass that the track needs. 1 when no other track can start now. */
static int run_pass(uint32_t track, const track_setting *s)
{
    pass_request request;
    if (!needed_pass(track, s, &request))
        return 0;
    const int32_t r = script_runner_start(s->generator, &request);
    if (r == SCRIPT_RUNNER_LATER)
        return 1; /* the track stays next */
    last_track = track;
    mantra_track_start_run(&tracks[track], slot_of(&request));
    if (r == 0)
        return 1;
    mantra_track_script_failed(&tracks[track], slot_of(&request), &request.inputs, r);
    return 0;
}

/* Claims the tracks that are on, releases the others, and sends the steps that the sequencer did
 * not take. */
static void update_tracks(void)
{
    for (uint32_t track = 0; track < track_count; ++track) {
        mantra_track *t = &tracks[track];
        track_setting s;
        if (!read_enabled(track, &s))
            mantra_track_stop(t, sequencer);
        else if (mantra_track_is_active(t) || mantra_track_claim(t, sequencer) == DK_OK)
            mantra_track_send_unsent(t, sequencer);
    }
}

/* Runs the script of the next track that needs a pass, when no script runs. */
static void run_next_pass(void)
{
    if (!script_runner_is_idle())
        return;
    const uint32_t first = last_track + 1u;
    for (uint32_t i = 0; i < track_count; ++i) {
        const uint32_t track = (first + i) % track_count;
        track_setting s;
        if (read_enabled(track, &s) && run_pass(track, &s))
            return;
    }
}

/* A job made a pass. It also plays when the inputs changed during the run: it is then outdated, and
 * made again. */
static void on_script_steps(const pass_request *request, int32_t status,
                            const uint8_t steps[GENERATOR_MASK_BYTES])
{
    mantra_track *t = &tracks[request->track];
    const pass_slot slot = slot_of(request);
    track_setting s;
    if (mantra_track_is_active(t) && read_enabled(request->track, &s) &&
        s.generator->script_hash == request->inputs.script_hash &&
        mantra_track_pass_number(t, slot) == request->pass) {
        if (status != 0)
            mantra_track_script_failed(t, slot, &request->inputs, status);
        else
            mantra_track_send_steps(t, sequencer, slot, &request->inputs, steps);
    }
    run_next_pass();
}

/* The sequencer's pass event: pass << 4 | track. */
static void on_pass(void *arg, uint32_t event)
{
    (void)arg;
    mantra_track *t = track_at(event & ((1u << EVENT_TRACK_BITS) - 1u));
    if (t && mantra_track_is_active(t))
        mantra_track_start_pass(t, event >> EVENT_TRACK_BITS);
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
    script_store_init();
    track_settings_init(settings, track_count);
    track_reader_init(sequencer);
    script_reader_init(files);
    last_track = track_count - 1u;
    script_runner_init(on_script_steps);
    return dk_sequencer_on_pass(sequencer, on_pass, 0);
}

void mantra_sync(void)
{
    update_tracks();
    run_next_pass();
}

void mantra_tick(void)
{
    script_reader_step();
    mantra_sync();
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
        step_mask_all(mask);
        return 0;
    }
    return mantra_track_current_steps(t, track_reader_is_stopped(track), pass, mask);
}

uint32_t mantra_current_script(uint32_t track)
{
    const mantra_track *t = track_at(track);
    return t ? mantra_track_current_script(t, track_reader_is_stopped(track)) : 0;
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
