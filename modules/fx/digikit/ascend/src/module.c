#include <dk/core/module.h>
#include <dk_glyphs.h>
#include <dk/page/gen/page_consts.h>
#include "module_ids.h"

static int32_t init(dk_module_ctx *ctx)
{
    dk_fx *fx = dk_fx_add(ctx, DK_FX_ID_ASCEND, "Ascend", "ASC");
    dk_fx_set_routes(fx, DK_ROUTE_SEND, DK_ROUTE_SEND);
    dk_page *p = dk_fx_add_page(fx, "Ascend", "ASC");
    dk_param *rate = dk_fx_page_add_param(p, "Sweep Rate", "RATE", DK_PERCENT, 0.04f, 0.30f, 0.10f);
    dk_fx_param_set_glyph(rate, &dk_glyph_fx_rate);
    dk_param *dir =
        dk_fx_page_add_param(p, "Sweep Direction", "DIR", DK_BIPOLAR, -64.0f, 63.0f, 63.0f);
    dk_fx_param_set_glyph(dir, &dk_glyph_fx_sweep_dir);
    dk_param *dens = dk_fx_page_add_param(p, "Notch Density", "DENS", DK_PERCENT, 0.0f, 1.0f, 0.5f);
    dk_fx_param_set_glyph(dens, &dk_glyph_fx_notch_density);
    dk_param *depth =
        dk_fx_page_add_param(p, "Notch Depth", "DEPTH", DK_PERCENT, 0.0f, 1.0f, 0.45f);
    dk_fx_param_set_glyph(depth, &dk_glyph_filter_notch_depth);
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
