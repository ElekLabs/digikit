/* The effect of __ID__, declared by tables: one effect with one GAIN knob and the framework's MIX knob. Saved kits keep the effect by
   module id + effect id: never rename either. */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>
/* Trace marks for C code: see sdk/README.md, "Tracing" (`<dk/core/trace.h>`, `DK_TRACE_LOG`). The DSP side uses `DK_STEP` of dk_trace.inc. */

const dk_module_def dk_module = {0};

/* The routes the effect may run on (DK_ROUTE_MASTER, DK_ROUTE_SEND or both) and the default one; the MIX knob's default (0 to 127). */
const dk_effect_def dk_module_effects[] = {
    {.size = sizeof(dk_effect_def),
     .id = "__NAME__",
     .label = "__TITLE__",
     .short_label = "__TAB__",
     .routes = DK_ROUTE_MASTER | DK_ROUTE_SEND,
     .route_def = DK_ROUTE_MASTER,
     .mix_def = 127,
     .flags = DK_EFFECT_MIX_SET},
};
const uint32_t dk_module_effects_count = sizeof dk_module_effects / sizeof dk_module_effects[0];

/* `dsp_min`, `dsp_max` and `dsp_def` are in the unit that the DSP reads. A signed knob shows -64 .. +63: DK_BIPOLAR with -64 to 63. */
const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "gain",
     .unit = "__NAME__",
     .label = "Gain",
     .short_label = "GAIN",
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 1.27f,
     .dsp_def = 0.5f},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];
