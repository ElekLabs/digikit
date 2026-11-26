/* The machine of test/track-word, declared by builder calls in init: one machine `tword` with one parameter.
   The DSP symbols are _tw_render, _tw_note_on and _tw_desc (`dsp = "tw"` in module.toml). */
#include <dk/core/module.h>
#include "module_ids.h"

static int32_t init(dk_module_ctx *ctx)
{
    dk_machine *m = dk_module_ctx_add_machine(ctx, DK_MACHINE_ID_TWORD, "TrackWord", "TWD");
    dk_page *p = dk_machine_add_page(m, "TrackWord", "TWORD");
    dk_page_add_param(p, "Level", "LEVEL", 127);
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
