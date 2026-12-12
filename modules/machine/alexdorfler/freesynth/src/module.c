/* The machine of alexdorfler/freesynth, declared by builder calls in init: one machine `freesynth` with six parameters on its knob page,
   in the order of FS_P_* (src/freesynth.h): TYPE, WAVE, EDIT1, EDIT2, GLIDE, LEVEL on knobs B C E F G H; knob A stays TUNE.
   The track's own FLTR, AMP and LFO pages shape the voice after the oscillator, as on a sample. The DSP is src/dsp/freesynth.s. */
#include <dk/core/module.h>
#include <dk/gen/page_consts.h>
#include "freesynth.h"
#include "module_ids.h"

static int32_t init(dk_module_ctx *ctx)
{
    dk_machine *m = dk_machine_add(ctx, DK_MACHINE_ID_FREESYNTH, "Freesynth", "FSYN");
    dk_page *p = dk_machine_add_page(m, "Freesynth", "FSYN");

    dk_param *type = dk_machine_page_add_param(p, "Type", "TYPE", FS_D_TYPE);
    dk_machine_param_set_range(type, 0, FS_TYPES - 1);
    dk_param *wave = dk_machine_page_add_param(p, "Wave", "WAVE", FS_D_WAVE);
    dk_machine_param_set_range(wave, 0, FS_WAVES - 1);
    dk_machine_page_add_param(p, "Edit 1", "ED1", FS_D_EDIT1);
    dk_machine_page_add_param(p, "Edit 2", "ED2", FS_D_EDIT2);
    dk_machine_page_add_param(p, "Glide", "GLID", FS_D_GLIDE);
    dk_machine_page_add_param(p, "Level", "LEV", FS_D_LEVEL);
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
