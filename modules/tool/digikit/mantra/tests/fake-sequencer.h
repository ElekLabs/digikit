/* A fake sequencer service and the SDK calls around it, for the host drivers of digikit/mantra (lifecycle-driver.c, queries-driver.c). The service has the contract of sdk/decl/imports/sequencer.toml: a claim is refused for a
 * track the device lacks or another owner holds, a mask only for an owned track; a mask of pass 0 is kept apart (`first_calls`, `first_seen`) from those of the passes after (`mask_*`). The test sets what it answers (`owner_other`, `claim_result`, `track_result`, `track_steps`) and reads what happened (`owned`, `claims`, `mask_*`).
 * The including driver defines TRACKS (16) and includes fake-settings.h first. Included once by a driver. */
#ifndef FAKE_SEQUENCER_H
#define FAKE_SEQUENCER_H
#include "../src/c/generators.h"

uint32_t owned;
uint32_t claims;
uint32_t releases;
static dk_sequencer_pass_fn *pass_fn;
static void *pass_arg;
uint32_t mask_calls;
uint32_t mask_track;
uint32_t mask_pass;
uint8_t mask_seen[GENERATOR_MASK_BYTES];
/* The masks of pass 0, the first pass of every start: counted and kept apart from the masks of the passes after. */
uint32_t first_calls;
uint8_t first_seen[GENERATOR_MASK_BYTES];
int owner_other;
/* A refusal of a claim other than another owner's (the contract of the call is broken): 0 for none. */
int32_t claim_result;
/* A refusal of a mask the service would take: 0 for none. */
int32_t mask_result;
/* What the service answers to a length question: the result code and the length (the firmware's rule is the service's, with its own tests). */
int32_t track_result;
uint32_t track_steps;
uint32_t length_asked;
/* What the service answers to a position question: DK_OK with `position_step` (the transport plays or is paused), DK_E_STATE (stopped), or another refusal. */
int32_t position_result;
uint32_t position_step;
/* The page of 16 steps the trig keys show: 0 or more, or a negative status. */
int32_t page_result;
/* The Freeze: the calls made and the track of the last, and what the service answers (0 to do it, or a refusal). */
uint32_t freeze_calls;
uint32_t freeze_track;
int32_t freeze_result;
/* Runs inside each Freeze call (0: none): a test looks at the world as the service sees it at that moment. */
void (*freeze_probe)(void);
uint32_t logs;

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
void dk_log(uint32_t level, const char *msg, uint32_t value)
{
    (void)level;
    (void)msg;
    (void)value;
    ++logs;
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
