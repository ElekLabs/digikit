/* The effect of test/step-beacon: one master effect with no knob of its own, declared by tables.
   The audio passes unchanged (the routine copies its input), so MIX does not matter. */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>

const dk_module_def dk_module = {0};

const dk_effect_def dk_module_effects[] = {
    {.size = sizeof(dk_effect_def), .id = "beacon", .label = "Step beacon", .short_label = "BCN"},
};
const uint32_t dk_module_effects_count = sizeof dk_module_effects / sizeof dk_module_effects[0];
