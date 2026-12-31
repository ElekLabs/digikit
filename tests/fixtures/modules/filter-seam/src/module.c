/* test/filter-seam: one effect with one knob, ON. The work is in src/dsp/body.inc. */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>

const dk_effect_def dk_module_effects[] = {
    {.size = sizeof(dk_effect_def), .id = "seam", .label = "Seam Test", .short_label = "SEM"},
};
const uint32_t dk_module_effects_count = sizeof dk_module_effects / sizeof dk_module_effects[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "on",
     .unit = "seam",
     .label = "On",
     .short_label = "ON",
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 1.27f,
     .dsp_def = 0.0f},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];

static int32_t init(dk_module_ctx *ctx)
{
    (void)ctx;
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
