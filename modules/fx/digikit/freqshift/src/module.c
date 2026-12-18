/* The effect of freqshift, declared by builder calls in init: one effect `fshift`. Its DSP symbols are _fs_process and _fs_desc
   (`dsp = "fs"` in module.toml).
   Saved kits keep the effect by module id + effect id: never rename either.
   The page comes after CHO in the FX view, with the framework's MIX knob. The effect starts as a send effect:
   a send has no dry path of its own, so MIX is the return level and starts at 127 (0 would add nothing).
   The user may move it to the master; there MIX 127 is the fully shifted sound. MIX is one value for both routes.
   SHIFT is bipolar: the shown value -64 .. +63 is the float the routine reads. 0 is no shift; |v| = 1 is about 0.1 Hz,
   the ends are about +-2 kHz, exponential in between (the table is in docs/findings/54-module-cookbook.md). */
#include <dk/core/module.h>
#include <dk_glyphs.h>
#include <dk/page/gen/page_consts.h>
#include "module_ids.h"

static int32_t init(dk_module_ctx *ctx)
{
    dk_fx *fx = dk_fx_add(ctx, DK_FX_ID_FSHIFT, "Freq Shifter", "FSH");
    dk_fx_set_routes(fx, DK_ROUTE_SEND | DK_ROUTE_MASTER, DK_ROUTE_SEND);
    dk_page *p = dk_fx_add_page(fx, "Freq Shifter", "FSH");
    dk_param *shift =
        dk_fx_page_add_param(p, "Freq Shift", "SHIFT", DK_BIPOLAR, -64.0f, 63.0f, 0.0f);
    dk_fx_param_set_glyph(shift, &dk_glyph_fx_freqshift);
    dk_param *spread =
        dk_fx_page_add_param(p, "Stereo Spread", "SPREAD", DK_PERCENT, 0.0f, 8.0f, 0.0f);
    dk_fx_param_set_glyph(spread, &dk_glyph_fx_spread);
    dk_fx_page_add_param(p, "Drift Depth", "DRIFT", DK_PERCENT, 0.0f, 4.0f, 0.0f);
    dk_param *rate =
        dk_fx_page_add_param(p, "Drift Rate", "RATE", DK_PERCENT, 0.03125f, 0.125f, 0.0625f);
    dk_fx_param_set_glyph(rate, &dk_glyph_fx_rate);
    dk_param *fdbk = dk_fx_page_add_param(p, "Feedback", "FDBK", DK_PERCENT, 0.0f, 0.8f, 0.0f);
    dk_fx_param_set_glyph(fdbk, &dk_glyph_fx_feedback);
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
