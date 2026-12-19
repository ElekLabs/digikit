/* test/sequencer-mask: owns every voice track for trig shaping and rests the steps 5 and 13 (indices 4 and 12) of each pass of each of them, for the LED test of the sequencer service (the
 * trig keys of a rested step show another value). `init` publishes the mask of pass 0, the first pass of every start, which also rests step 9 (index 8) so that the first pass differs from the
 * ones after it: the keys show it before the first play and while the transport is stopped. The pass callback publishes the mask of the next pass as soon as a pass begins, as a generator module does. Unloading the module gives the tracks back (`Provider::detach`): there is no `fini`. */
#include <dk/core/module.h>
#include <dk/shared/imports.h>

static dk_sequencer *seq;

/* all 128 bits set but steps 4 and 12 */
static const uint8_t MASK[16] = {0xef, 0xef, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
                                 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff};

/* the same but step 9 too: the first pass of every start */
static const uint8_t FIRST[16] = {0xef, 0xee, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
                                  0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff};

/* event = pass << 4 | track */
static void on_pass(void *arg, uint32_t event)
{
    (void)arg;
    (void)dk_sequencer_shape_mask(seq, event & 15u, (event >> 4) + 1u, MASK);
}

static int32_t init(dk_module_ctx *ctx)
{
    int32_t r = dk_sequencer_open(ctx, &seq);
    if (r != 0)
        return r;
    r = dk_sequencer_shape_claim(seq, (1u << dk_device_track_count()) - 1u);
    if (r != 0)
        return r;
    for (uint32_t track = 0; track < dk_device_track_count(); ++track)
        (void)dk_sequencer_shape_mask(seq, track, 0, FIRST);
    return dk_sequencer_on_pass(seq, on_pass, 0);
}

const dk_module_def dk_module = {.init = init};
