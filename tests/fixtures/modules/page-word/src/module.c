/* The machine of test/page-word, declared by builder calls in init: one machine `pword` with one parameter.
   The DSP symbols are _pw_render, _pw_note_on and _pw_desc (`dsp = "pw"` in module.toml). */
#include <dk/core/module.h>
#include "module_ids.h"

static int32_t init(dk_module_ctx *ctx)
{
    dk_machine *m = dk_module_ctx_add_machine(ctx, DK_MACHINE_ID_PWORD, "PageWord", "PWD");
    dk_page *p = dk_machine_add_page(m, "PageWord", "PWORD");
    dk_page_add_param(p, "Level", "LEVEL", 127);
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
