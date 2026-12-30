/* The effect of test/dyn-fx-gain-bipolar: one effect `gain` with one signed knob, declared by tables.
   Tab GBP. BIAS is p0, -64 .. +63, default 0: the routine scales the block by 1 + p0 / 64.
   The MIX knob starts at 127 (wet). The effect starts as a send and can be switched to the master (the route path of a module that defaults to SEND, as the frequency shifter does). */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>

const dk_module_def dk_module = {0};

const dk_effect_def dk_module_effects[] = {
    {.size = sizeof(dk_effect_def),
     .id = "gain",
     .label = "Test Gain Bipolar",
     .short_label = "GBP",
     .routes = DK_ROUTE_SEND | DK_ROUTE_MASTER,
     .route_def = DK_ROUTE_SEND},
};
const uint32_t dk_module_effects_count = sizeof dk_module_effects / sizeof dk_module_effects[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "bias",
     .unit = "gain",
     .label = "Bias",
     .short_label = "BIAS",
     .display = DK_BIPOLAR,
     .dsp_min = -64.0f,
     .dsp_max = 63.0f,
     .dsp_def = 0.0f},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];
