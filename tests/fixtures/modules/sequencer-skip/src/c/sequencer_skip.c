/* test/sequencer-skip: skips track 1 (index 0) in `init`. Opening the service makes the hard NEED on the `sequencer` service, so the card's service file is loaded with it. There is no
 * `fini`: the service lifts the claim when this module unloads (`Provider::detach`), which is what the fixture shows. A refusal of either call (not 0) fails the init and the module does
 * not load. */
#include <dk/core/module.h>
#include <dk/gen/imports.h>

static dk_sequencer *seq;

static int32_t init(dk_module_ctx *ctx)
{
    int32_t r = dk_sequencer_open(ctx, &seq);
    if (r != 0)
        return r;
    return dk_sequencer_skip_tracks(seq, 1u << 0);
}

const dk_module_def dk_module = {.init = init};
