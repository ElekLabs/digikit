/* The effect of alexdorfler/tube: a valve stage for the master or a send, in the spirit of the groovebox valve output. GAIN drives it, LEVEL sets
   the output; the framework's MIX blends dry and wet. Saved kits keep the effect by module id + effect id: never rename either. */
#include <dk/core/module.h>
#include <dk/gen/page_consts.h>
#include "module_ids.h"

static int32_t init(dk_module_ctx *ctx)
{
    dk_fx *fx = dk_fx_add(ctx, DK_FX_ID_TUBE, "Tube", "TUB");
    dk_page *p = dk_fx_add_page(fx, "Tube", "TUB");
    dk_fx_page_add_param(p, "Gain", "GAIN", DK_PERCENT, 0.0f, 1.27f, 0.4f);
    dk_fx_page_add_param(p, "Level", "LEV", DK_PERCENT, 0.0f, 1.27f, 1.0f);
    dk_fx_set_routes(fx, DK_ROUTE_MASTER | DK_ROUTE_SEND, DK_ROUTE_MASTER);
    dk_fx_set_mix(fx, 127);
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
