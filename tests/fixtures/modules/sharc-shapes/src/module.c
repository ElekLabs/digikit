/* The machine of test/sharc-shapes, declared by builder calls in init: one machine `probe` whose one parameter PROBE picks the
   instruction or loop shape the DSP runs (see src/dsp/sharc_shapes.s). The DSP symbols are _sh_render, _sh_note_on and _sh_desc
   (`dsp = "sh"` in module.toml). */
#include <dk/core/module.h>
#include "module_ids.h"

static int32_t init(dk_module_ctx *ctx)
{
    dk_machine *m = dk_machine_add(ctx, DK_MACHINE_ID_PROBE, "Shapes", "SHP");
    dk_page *p = dk_machine_add_page(m, "Shapes", "SHAPES");
    dk_machine_page_add_param(p, "Probe", "PROBE", 0);
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
