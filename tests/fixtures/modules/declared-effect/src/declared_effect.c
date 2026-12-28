/* test/declared-effect: the effect `gain` with its knob GAIN, 0 to 1.27 with the default 0.5, as tables. It runs on the master. */
#include <dk/core/module.h>
#include <dk/page/gen/page_consts.h>
#include <dk/platform/declaration.h>

const dk_module_def dk_module = {0};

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
     .dsp_max = 1.27f,
     .dsp_def = 0.5f},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];
