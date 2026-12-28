/* test/commit-demo: a machine with three params and an effect, declared by tables (docs/plans/sdk.md 6.2).
   The DSP symbols are _cmach_render, _cmach_note_on, _cmach_desc, _cfx_process and _cfx_desc. */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>
#include <dk/page/gen/page_consts.h>

/* The click action of the third param: nothing to do. */
static void go_click(void *arg, uint32_t track, int32_t value)
{
    (void)arg;
    (void)track;
    (void)value;
}

const dk_module_def dk_module = {0};

const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def), .id = "cmach", .label = "Commit", .short_label = "CMT"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];

const dk_effect_def dk_module_effects[] = {
    {.size = sizeof(dk_effect_def),
     .id = "cfx",
     .label = "Commit FX",
     .short_label = "CFX",
     .routes = DK_ROUTE_SEND | DK_ROUTE_MASTER,
     .route_def = DK_ROUTE_SEND},
};
const uint32_t dk_module_effects_count = sizeof dk_module_effects / sizeof dk_module_effects[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "tone",
     .unit = "cmach",
     .label = "Tone",
     .short_label = "TONE",
     .max = 127 << 8,
     .def = 64 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "mode",
     .unit = "cmach",
     .label = "Mode",
     .short_label = "MODE",
     .flags = DK_PARAM_LATCHED,
     .max = 3 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "go",
     .unit = "cmach",
     .label = "Go",
     .short_label = "GO",
     .on_click = go_click,
     .max = 127 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "gain",
     .unit = "cfx",
     .label = "Gain",
     .short_label = "GAIN",
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 1.27f,
     .dsp_def = 0.5f},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];
