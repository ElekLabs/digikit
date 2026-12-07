/* test/glyph-params: a machine with two params and an effect with one. LEVEL of the machine and DEPTH of the effect draw the default set's filter/cutoff glyph in their cell in place
   of the stock knob; PLAIN keeps the stock knob. The DSP routines do nothing (the symbols are _gmach_render, _gmach_note_on, _gmach_desc, _gfx_process and _gfx_desc). */
#include <dk/core/module.h>
#include <dk/gen/page_consts.h>
#include <dk_glyphs.h>
#include "module_ids.h"

static int32_t init(dk_module_ctx *ctx)
{
    dk_machine *m = dk_machine_add(ctx, DK_MACHINE_ID_GMACH, "Glyphs", "GLY");
    dk_page *p = dk_machine_add_page(m, "Glyphs", "GLY");
    dk_param *level = dk_machine_page_add_param(p, "Level", "LEVEL", 0);
    dk_machine_param_set_glyph(level, &dk_glyph_filter_cutoff);
    dk_machine_page_add_param(p, "Plain", "PLAIN", 64);

    dk_fx *fx = dk_fx_add(ctx, DK_FX_ID_GFX, "Glyph FX", "GFX");
    dk_fx_set_routes(fx, DK_ROUTE_MASTER, DK_ROUTE_MASTER);
    dk_page *fp = dk_fx_add_page(fx, "Glyph FX", "GFX");
    dk_param *depth = dk_fx_page_add_param(fp, "Depth", "DEPTH", DK_PERCENT, 0.0f, 1.0f, 0.0f);
    dk_fx_param_set_glyph(depth, &dk_glyph_filter_cutoff);
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
