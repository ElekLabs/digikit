/* A fake sequencer service, as in sdk/decl/imports/sequencer.toml. It records pass 0 steps
 * (`first_*`) apart from later passes (`mask_*`). Include it once in a driver. */
#ifndef FAKE_SEQUENCER_H
#define FAKE_SEQUENCER_H
#include <assert.h>
#include <string.h>

#include <dk/platform/trig_edit.h>

#include "fake-log.h"
#include "generator/step_mask.h"

#define TRACKS 16u

uint32_t owned;
uint32_t claims;
uint32_t releases;
static dk_sequencer_pass_fn *pass_fn;
static void *pass_arg;
uint32_t mask_calls;
uint32_t mask_track;
uint32_t mask_pass;
uint8_t mask_seen[GENERATOR_MASK_BYTES];
/* The sent pass 0 steps: the count and the last one. */
uint32_t first_calls;
uint8_t first_seen[GENERATOR_MASK_BYTES];
int owner_other;
/* A claim error other than DK_E_CLAIMED; 0 for none. */
int32_t claim_result;
/* An error for sent steps; 0 for none. */
int32_t mask_result;
/* The answer to a length request. */
int32_t track_result;
uint32_t track_steps;
uint32_t length_asked;
/* The answer to a position request: DK_OK (playing or paused), DK_E_STATE (stopped) or an error. */
int32_t position_result;
uint32_t position_step;
/* The page of 16 steps the trig keys show: 0 or more, or a negative status. */
int32_t page_result;
/* The Freeze calls, their last track and the answer. */
uint32_t freeze_calls;
uint32_t freeze_track;
int32_t freeze_result;
/* Called inside each Freeze call; 0 for none. */
void (*freeze_probe)(void);
/* The trigs, the answer to a trig request and the request count. */
dk_trig_state trigs_state;
int32_t trigs_result;
uint32_t trigs_asked;

/* Also calls `fake_log_reset`. The trigs are steps 0 to 7. */
static inline void fake_sequencer_reset(void)
{
    track_result = 0;
    track_steps = 16;
    length_asked = 0;
    position_result = 0;
    position_step = 0;
    page_result = 0;
    freeze_calls = 0;
    freeze_result = 0;
    freeze_probe = 0;
    owned = claims = releases = mask_calls = first_calls = 0;
    owner_other = 0;
    claim_result = 0;
    mask_result = 0;
    pass_fn = 0;
    memset(&trigs_state, 0, sizeof trigs_state);
    trigs_state.trig[0] = 0xff;
    trigs_result = 0;
    trigs_asked = 0;
    fake_log_reset();
}

uint32_t dk_device_track_count(void)
{
    return TRACKS;
}
int32_t dk_sequencer_open(dk_module_ctx *ctx, dk_sequencer **out)
{
    (void)ctx;
    *out = (dk_sequencer *)1;
    return 0;
}
int32_t dk_sequencer_on_pass(dk_sequencer *seq, dk_sequencer_pass_fn *fn, void *arg)
{
    (void)seq;
    pass_fn = fn;
    pass_arg = arg;
    return 0;
}
int32_t dk_sequencer_track_length(dk_sequencer *seq, uint32_t track, uint32_t *len)
{
    (void)seq;
    (void)track;
    ++length_asked;
    if (track_result == 0)
        *len = track_steps;
    return track_result;
}
int32_t dk_sequencer_trigs(dk_sequencer *seq, uint32_t track, dk_trig_state *out)
{
    (void)seq;
    (void)track;
    ++trigs_asked;
    if (trigs_result == 0)
        *out = trigs_state;
    return trigs_result;
}
int32_t dk_sequencer_position(dk_sequencer *seq, uint32_t track, uint32_t *step)
{
    (void)seq;
    (void)track;
    if (position_result == 0)
        *step = position_step;
    return position_result;
}
int32_t dk_sequencer_page(dk_sequencer *seq)
{
    (void)seq;
    return page_result;
}
int32_t dk_sequencer_freeze_rests(dk_sequencer *seq, uint32_t track)
{
    (void)seq;
    ++freeze_calls;
    freeze_track = track;
    if (freeze_probe)
        freeze_probe();
    return freeze_result;
}
int32_t dk_sequencer_shape_claim(dk_sequencer *seq, uint32_t tracks)
{
    (void)seq;
    if (tracks & ~((1u << TRACKS) - 1u))
        return DK_E_RANGE;
    if (owner_other)
        return DK_E_CLAIMED;
    if (claim_result)
        return claim_result;
    owned |= tracks;
    ++claims;
    return 0;
}
int32_t dk_sequencer_shape_release(dk_sequencer *seq, uint32_t track)
{
    (void)seq;
    owned &= ~(1u << track);
    ++releases;
    return 0;
}
int32_t dk_sequencer_shape_mask(dk_sequencer *seq, uint32_t track, uint32_t pass,
                                const uint8_t *mask)
{
    (void)seq;
    if (!(owned >> track & 1u))
        return DK_E_CLAIMED;
    if (mask_result)
        return mask_result;
    if (pass == 0) {
        ++first_calls;
        memcpy(first_seen, mask, GENERATOR_MASK_BYTES);
        return 0;
    }
    ++mask_calls;
    mask_track = track;
    mask_pass = pass;
    memcpy(mask_seen, mask, GENERATOR_MASK_BYTES);
    return 0;
}

#endif
