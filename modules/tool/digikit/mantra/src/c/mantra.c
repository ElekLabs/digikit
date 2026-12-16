/* mantra: see mantra.h. Statics are private to this file; the page and the module reach them through the verbs only. */
#include "mantra.h"

#include <dk/core/log.h>

#include "generators.h"
#include "lanes.h"
#include "workbench_descriptor.h"

/* The generator choice of workbench.toml lists the generators of the table. */
_Static_assert(WB_SETTING_GEN1_COUNT == GENERATORS_COUNT,
               "the generator choice of workbench.toml and the generator table differ");
_Static_assert(WB_SETTING_GEN2_COUNT == GENERATORS_COUNT, "as lane 1");
_Static_assert(WB_SETTING_GEN3_COUNT == GENERATORS_COUNT, "as lane 1");

#define TRACKS 16u
#define EVENT_TRACK_BITS 4u
/* The length of a track on a device whose firmware has no readable track length (the service answers DK_E_NOT_FOUND): one bar of sixteenths. */
#define STEPS_WITHOUT_LENGTH 16u

static dk_sequencer *sequencer;
static uint32_t track_count;
static uint32_t driven;
/* Set once the length call has been refused for good and logged. */
static uint32_t length_refused;
/* The mask for the next pass of each driven track, and the one in force. */
static uint8_t next_mask[TRACKS][GENERATOR_MASK_BYTES];
static uint8_t mask_now[TRACKS][GENERATOR_MASK_BYTES];

static void all_steps(uint8_t out[GENERATOR_MASK_BYTES])
{
    for (uint32_t b = 0; b < GENERATOR_MASK_BYTES; ++b)
        out[b] = 0xff;
}

void mantra_init(dk_sequencer *seq, uint32_t tracks)
{
    sequencer = seq;
    track_count = tracks < TRACKS ? tracks : TRACKS;
    driven = 0;
    length_refused = 0;
    for (uint32_t t = 0; t < TRACKS; ++t) {
        all_steps(next_mask[t]);
        all_steps(mask_now[t]);
    }
}

int32_t mantra_drive(uint32_t track)
{
    if (track >= track_count)
        return DK_E_RANGE;
    int32_t r = dk_sequencer_shape_claim(sequencer, 1u << track);
    if (r == DK_OK) {
        driven |= 1u << track;
        all_steps(next_mask[track]);
        all_steps(mask_now[track]);
    }
    return r;
}

void mantra_release(uint32_t track)
{
    if (track >= TRACKS || !(driven >> track & 1u))
        return;
    (void)dk_sequencer_shape_release(sequencer, track);
    driven &= ~(1u << track);
    all_steps(mask_now[track]);
}

void mantra_sync(void)
{
    uint32_t wanted = lanes_tracks(track_count);
    for (uint32_t t = 0; t < track_count; ++t) {
        if ((driven & ~wanted) >> t & 1u)
            mantra_release(t);
        else if ((wanted & ~driven) >> t & 1u)
            (void)mantra_drive(
                t); /* refused while another module owns the track: tried again at the next sync */
    }
}

/* The steps `track` plays before it wraps: the firmware's, from the service. 0 means no answer this pass, and the pass is left to the mask in force: DK_E_BUSY (no pattern is live now) and DK_E_RANGE (the pattern is
 * being rebuilt) are asked again at the next pass; any other error (DK_E_CONTRACT: the call is refused for good) is logged once. DK_E_NOT_FOUND alone is the device's: its firmware has no readable track length, so
 * it plays STEPS_WITHOUT_LENGTH. */
static uint32_t length_of(uint32_t track)
{
    uint32_t length = 0;
    int32_t r = dk_sequencer_track_length(sequencer, track, &length);
    switch (r) {
    case DK_OK:
        return length;
    case DK_E_NOT_FOUND:
        return STEPS_WITHOUT_LENGTH;
    case DK_E_BUSY:
    case DK_E_RANGE:
        return 0;
    default:
        if (!length_refused) {
            length_refused = 1;
            dk_log(DK_LOG_WARN, "mantra length refused", (uint32_t)r);
        }
        return 0;
    }
}

void mantra_on_pass(void *arg, uint32_t event)
{
    (void)arg;
    uint32_t track = event & ((1u << EVENT_TRACK_BITS) - 1u);
    uint32_t pass = event >> EVENT_TRACK_BITS;
    lane l;
    if (track >= track_count || !(driven >> track & 1u) || !lanes_for_track(track, track_count, &l))
        return;
    const dk_generator_info *g = generators_find(l.generator);
    if (!g)
        return;
    uint32_t length = length_of(track);
    if (length < 1u || length > GENERATOR_MAX_STEPS)
        return;
    for (uint32_t b = 0; b < GENERATOR_MASK_BYTES; ++b)
        mask_now[track][b] = next_mask[track][b];
    const int32_t values[4] = {(int32_t)l.params.density, (int32_t)l.params.variant, 0, 0};
    generators_mask(g, values, pass + 1u, length, track, next_mask[track]);
    (void)dk_sequencer_shape_mask(sequencer, track, pass + 1u, next_mask[track]);
}

uint32_t mantra_driven(void)
{
    return driven;
}

void mantra_mask(uint32_t track, uint8_t out[GENERATOR_MASK_BYTES])
{
    if (track >= TRACKS || !(driven >> track & 1u)) {
        all_steps(out);
        return;
    }
    for (uint32_t b = 0; b < GENERATOR_MASK_BYTES; ++b)
        out[b] = mask_now[track][b];
}
