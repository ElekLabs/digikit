/* The machine of alexdorfler/freesynth, declared by builder calls in init: one machine `freesynth` with five parameters on its knob page,
   in the order of FS_P_* (src/freesynth.h): WAVE, EDIT, MOD, SPEED, DEPTH. They take knobs B C E F G; TUNE and LEV stay the stock knobs.
   The track's own FLTR, AMP and LFO pages shape the voice after the oscillator, as on a sample. The DSP is src/dsp/freesynth.s. */
#include <dk/core/module.h>
#include <dk/gen/page_consts.h>
#include "freesynth.h"
#include "module_ids.h"

static int32_t init(dk_module_ctx *ctx)
{
    dk_machine *m = dk_machine_add(ctx, DK_MACHINE_ID_FREESYNTH, "Freesynth", "FSYN");
    dk_page *p = dk_machine_add_page(m, "Freesynth", "FSYN");

    dk_param *wave = dk_machine_page_add_param(p, "Wave", "WAVE", FS_D_WAVE);
    dk_machine_param_set_range(wave, 0, FS_WAVES - 1);
    dk_machine_page_add_param(p, "Edit", "EDIT", FS_D_EDIT);
    dk_param *mod = dk_machine_page_add_param(p, "Mod", "MOD", FS_D_MOD);
    dk_machine_param_set_range(mod, 0, FS_MODS - 1);
    dk_machine_page_add_param(p, "Speed", "SPD", FS_D_SPEED);
    dk_param *depth = dk_machine_page_add_param(p, "Depth", "DEP", FS_D_DEPTH);
    dk_machine_param_set_row(depth, DK_ROW_PAN);
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
