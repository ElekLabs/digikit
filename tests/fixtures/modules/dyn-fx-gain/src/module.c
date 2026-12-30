/* The effect of test/dyn-fx-gain: one effect `gain` with one knob, declared by tables.
   A trace mark in init (DK_TRACE_LOG) exists only in a --trace build.
   Tab GAN. GAIN is p0, 0 to 1.27: the shown value 0 .. 127 is the gain in percent, so the default 50 is 0.5.
   The MIX knob starts at 127 (wet). */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>
#include <dk/core/trace.h>

const dk_effect_def dk_module_effects[] = {
    {.size = sizeof(dk_effect_def), .id = "gain", .label = "Test Gain", .short_label = "GAN"},
};
const uint32_t dk_module_effects_count = sizeof dk_module_effects / sizeof dk_module_effects[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "gain",
     .unit = "gain",
     .label = "Gain",
     .short_label = "GAIN",
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 1.27f,
     .dsp_def = 0.5f},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];

static int32_t init(dk_module_ctx *ctx)
{
    (void)ctx;
    DK_TRACE_LOG("dyn-fx-gain init", 1);
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
