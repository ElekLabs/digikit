/* test/sequencer-mute: mutes track 0 (index 0) in `init`. The call makes the hard NEED on the `sequencer` service, so the card's service file is loaded with it. There is no `fini`: the
 * service lifts the mute when this module unloads (`Provider::detach`), which is what the fixture shows. A refusal of the call (not 0) fails the init and the module does not load. */
#include <dk/core/module.h>
#include <dk/gen/imports.h>

static int32_t init(dk_module_ctx *ctx)
{
    return dk_sequencer_track_mute(ctx, 0, 1);
}

const dk_module_def dk_module = {.init = init};
