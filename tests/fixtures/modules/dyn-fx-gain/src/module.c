/* The effect of test/dyn-fx-gain: one effect `gain` with one knob, declared with builder calls in init.
   A trace mark in init (DK_TRACE_LOG) exists only in a --trace build.
   Tab GAN. GAIN is p0, 0 to 1.27: the shown value 0 .. 127 is the gain in percent, so the default 50 is 0.5.
   The MIX knob starts at 127 (wet). */
#include <dk/core/module.h>
#include <dk/page/gen/page_consts.h>
#include <dk/core/trace.h>
#include "module_ids.h"

static int32_t init(dk_module_ctx *ctx)
{
    dk_fx *fx = dk_fx_add(ctx, DK_FX_ID_GAIN, "Test Gain", "GAN");
    dk_page *p = dk_fx_add_page(fx, "Test Gain", "GAN");
    dk_fx_page_add_param(p, "Gain", "GAIN", DK_PERCENT, 0.0f, 1.27f, 0.5f);
    DK_TRACE_LOG("dyn-fx-gain init", 1);
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
