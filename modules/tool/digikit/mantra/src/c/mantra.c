/* mantra: see mantra.h. Statics are private to this file; the page and the module reach them through the verbs only. */
#include "mantra.h"

#include "generators/generators.h"
#include "lanes.h"
#include "workbench_descriptor.h"

/* The generator choice of workbench.toml lists the generators of the table. */
_Static_assert(WB_SETTING_GEN1_COUNT == GENERATORS_COUNT,
               "the generator choice of workbench.toml and the generator table differ");
_Static_assert(WB_SETTING_GEN2_COUNT == GENERATORS_COUNT, "as lane 1");
_Static_assert(WB_SETTING_GEN3_COUNT == GENERATORS_COUNT, "as lane 1");

#define TRACKS 16u
#define EVENT_TRACK_BITS 4u

static dk_sequencer *sequencer;
static uint32_t track_count;
static uint32_t driven;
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

void mantra_on_pass(void *arg, uint32_t event)
{
    (void)arg;
    uint32_t track = event & ((1u << EVENT_TRACK_BITS) - 1u);
    uint32_t pass = event >> EVENT_TRACK_BITS;
    lane l;
    if (track >= track_count || !(driven >> track & 1u) || !lanes_for_track(track, track_count, &l))
        return;
    const generator *g = generators_find(l.generator);
    if (!g)
        return;
    uint32_t length = lanes_length();
    if (length < 1u || length > GENERATOR_MAX_STEPS)
        length = 16;
    for (uint32_t b = 0; b < GENERATOR_MASK_BYTES; ++b)
        mask_now[track][b] = next_mask[track][b];
    generators_mask(g, &l.params, pass + 1u, length, next_mask[track]);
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
