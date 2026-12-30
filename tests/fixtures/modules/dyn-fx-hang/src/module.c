/* The effect of test/dyn-fx-hang: one effect `hang` with one knob (unused by the routine), declared by tables. Starts as a send. */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>

const dk_module_def dk_module = {0};

const dk_effect_def dk_module_effects[] = {
    {.size = sizeof(dk_effect_def),
     .id = "hang",
     .label = "Test FX Hang",
     .short_label = "HNG",
     .routes = DK_ROUTE_SEND | DK_ROUTE_MASTER,
     .route_def = DK_ROUTE_SEND},
};
const uint32_t dk_module_effects_count = sizeof dk_module_effects / sizeof dk_module_effects[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "gain",
     .unit = "hang",
     .label = "Gain",
     .short_label = "GAIN",
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 1.27f,
     .dsp_def = 0.5f},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];
