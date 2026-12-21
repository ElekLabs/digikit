/* mantra: see mantra.h. The state of each track is in driven_track; this file joins the tracks to the
 * services and the settings. */
#include "mantra.h"

#include <dk/core/log.h>
#include <dk/platform/settings.h>

#include "driven_track.h"
#include "generators.h"
#include "track_settings.h"

#define TRACKS 16u
#define EVENT_TRACK_BITS 4u
/* The length of a track on a device whose firmware has no readable track length: one bar of sixteenths. */
#define STEPS_WITHOUT_LENGTH 16u

static dk_sequencer *sequencer;
static uint32_t track_count;
static driven_track tracks[TRACKS];
/* Set once the length call is refused for good and logged. */
static int length_refused;

static driven_track *track_at(uint32_t track)
{
    return track < track_count ? &tracks[track] : 0;
}

int32_t mantra_start(dk_module_ctx *ctx)
{
    dk_settings *settings = 0;
    int32_t r = dk_settings_open(ctx, &settings);
    if (r != DK_OK)
        return r;
    r = dk_sequencer_open(ctx, &sequencer);
    if (r != DK_OK)
        return r;
    const uint32_t device_tracks = (uint32_t)dk_device_track_count();
    track_count = device_tracks < TRACKS ? device_tracks : TRACKS;
    length_refused = 0;
    for (uint32_t t = 0; t < TRACKS; ++t)
        driven_track_init(&tracks[t], t);
    track_settings_init(settings, track_count);
    return dk_sequencer_on_pass(sequencer, mantra_on_pass, 0);
}

/* 1 when the settings make mantra drive `track`: on, with a generator this build has. A track whose generator
 * is gone plays as programmed. */
static int wants(uint32_t track, track_setting *s)
{
    track_settings_read(track, s);
    return s->on && s->generator;
}

/* The steps `track` plays before it wraps, from the sequencer service. 0 means none now, and the pass is left
 * to the mask in force. DK_E_BUSY (no pattern is live) and DK_E_RANGE (the pattern is being rebuilt) are
 * asked again at the next pass. DK_E_NOT_FOUND is a device whose firmware has no readable length: it plays
 * STEPS_WITHOUT_LENGTH. Any other error (DK_E_CONTRACT: refused for good) is logged once. */
static uint32_t length_of(uint32_t track)
{
    uint32_t length = 0;
    const int32_t r = dk_sequencer_track_length(sequencer, track, &length);
    if (r == DK_OK)
        return length <= GENERATOR_MAX_STEPS ? length : 0;
    if (r == DK_E_NOT_FOUND)
        return STEPS_WITHOUT_LENGTH;
    if (r == DK_E_BUSY || r == DK_E_RANGE)
        return 0;
    if (!length_refused)
        dk_log(DK_LOG_WARN, "mantra length refused", (uint32_t)r);
    length_refused = 1;
    return 0;
}

static void sync_track(driven_track *t, uint32_t track)
{
    track_setting s;
    if (!wants(track, &s)) {
        driven_track_stop(t, sequencer);
        return;
    }
    if (!driven_track_is_driven(t) && driven_track_claim(t, sequencer) != DK_OK)
        return;
    /* The first mask is the service's for pass 0 of every start, so it is kept current whether or not the
     * transport runs: the length is asked here in each UI pass for each driven track. */
    const uint32_t length = length_of(track);
    if (!length)
        return;
    if (driven_track_needs_first(t, &s, length))
        driven_track_publish_first(t, sequencer, &s, length);
    if (driven_track_needs_republish(t, &s))
        driven_track_publish_next(t, sequencer, &s, length);
}

void mantra_sync(void)
{
    for (uint32_t track = 0; track < track_count; ++track)
        sync_track(&tracks[track], track);
}

void mantra_on_pass(void *arg, uint32_t event)
{
    (void)arg;
    const uint32_t track = event & ((1u << EVENT_TRACK_BITS) - 1u);
    const uint32_t pass = event >> EVENT_TRACK_BITS;
    driven_track *t = track_at(track);
    track_setting s;
    if (!t || !driven_track_is_driven(t) || !wants(track, &s))
        return;
    const uint32_t length = length_of(track);
    if (!length)
        return;
    driven_track_hear(t, pass);
    driven_track_publish_next(t, sequencer, &s, length);
}

uint32_t mantra_driven(void)
{
    uint32_t bits = 0;
    for (uint32_t track = 0; track < track_count; ++track)
        bits |= (uint32_t)driven_track_is_driven(&tracks[track]) << track;
    return bits;
}

uint32_t mantra_blocked(void)
{
    uint32_t bits = 0;
    for (uint32_t track = 0; track < track_count; ++track)
        bits |= (uint32_t)driven_track_is_blocked(&tracks[track]) << track;
    return bits;
}

/* 1 while the transport is stopped: the sequencer has no position then, and the next start plays the first pass. Any other answer (a position, or no pattern now) is not stopped. */
/* DK_E_STATE is the sequencer's answer for a stopped transport (dk_sequencer_position); any other refusal is not "stopped". */
static int stopped(uint32_t track)
{
    uint32_t step;
    return dk_sequencer_position(sequencer, track, &step) == DK_E_STATE;
}

int mantra_now(uint32_t track, uint32_t *pass, uint8_t mask[GENERATOR_MASK_BYTES])
{
    const driven_track *t = track_at(track);
    if (!t) {
        generators_all_steps(mask);
        return 0;
    }
    return driven_track_now(t, stopped(track), pass, mask);
}

int32_t mantra_position(uint32_t track)
{
    uint32_t step;
    if (!track_at(track) || dk_sequencer_position(sequencer, track, &step) != DK_OK)
        return -1;
    return (int32_t)step;
}

int32_t mantra_pattern_page(void)
{
    return dk_sequencer_page(sequencer);
}

int32_t mantra_freeze(uint32_t track)
{
    const driven_track *t = track_at(track);
    if (!t || !driven_track_is_driven(t))
        return DK_E_NOT_FOUND;
    return dk_sequencer_freeze_rests(sequencer, track);
}

uint32_t mantra_length(uint32_t track)
{
    const driven_track *t = track_at(track);
    return t && driven_track_is_driven(t) ? length_of(track) : 0;
}

uint32_t mantra_track_length(uint32_t track)
{
    return track_at(track) ? length_of(track) : 0;
}

uint32_t mantra_track_count(void)
{
    return track_count;
}

int32_t mantra_preview_masks(uint32_t track, uint32_t count, uint32_t *first, uint32_t *length,
                             uint8_t *masks, uint32_t stride)
{
    const driven_track *t = track_at(track);
    track_setting s;
    if (!t || count < 1u || count > MANTRA_PREVIEW_MAX)
        return DK_E_RANGE;
    *length = length_of(track);
    if (!wants(track, &s))
        return DK_E_NOT_FOUND;
    if (!*length)
        return DK_E_BUSY;
    const int idle = stopped(track);
    *first = driven_track_first_pass(t, idle);
    for (uint32_t i = 0; i < count; ++i)
        driven_track_preview_mask(t, &s, idle, i, *length, masks + i * stride);
    return DK_OK;
}
