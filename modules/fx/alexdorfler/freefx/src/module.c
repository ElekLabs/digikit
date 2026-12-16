/* The effect of alexdorfler/freefx: one effect processor of a classic groovebox. TYPE picks one of 48 effects (two knob steps each, the numbers
   are in src/freefx.h), EDIT1 and EDIT2 are its two controls; the framework's MIX blends dry and wet. Saved kits keep the effect by module id + effect
   id: never rename either. */
#include <dk/core/module.h>
#include <dk/gen/page_consts.h>
#include <dk_glyphs.h>
#include "module_ids.h"

static int32_t init(dk_module_ctx *ctx)
{
    dk_fx *fx = dk_fx_add(ctx, DK_FX_ID_FREEFX, "Freefx", "FFX");
    dk_page *p = dk_fx_add_page(fx, "Freefx", "FFX");
    /* 63.5 = 127 / 2: the type is the knob divided by 2, knob 95 and above is the last */
    dk_param *type = dk_fx_page_add_param(p, "Type", "TYPE", DK_PERCENT, 0.0f, 63.5f, 14.0f);
    dk_fx_param_set_glyph(type, &dk_glyph_fx_type_name); /* the effect's name in place of the knob */
    dk_fx_page_add_param(p, "Edit 1", "EDIT1", DK_PERCENT, 0.0f, 1.0f, 1.0f);
    dk_fx_page_add_param(p, "Edit 2", "EDIT2", DK_PERCENT, 0.0f, 1.0f, 0.0f);
    dk_fx_set_routes(fx, DK_ROUTE_MASTER | DK_ROUTE_SEND, DK_ROUTE_MASTER);
    dk_fx_set_mix(fx, 127);
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
