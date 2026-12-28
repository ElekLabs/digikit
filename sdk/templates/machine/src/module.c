/* The machine of __ID__, declared by tables: one machine `__NAME__` with one LEVEL parameter. The DSP symbols are _<id>_render, _<id>_note_on
   and _<id>_desc of src/dsp/__NAME__.s. The first parameter is word 0 of what the DSP reads, the next is word 1. */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>
/* Trace marks for C code: see sdk/README.md, "Tracing" (`<dk/core/trace.h>`, `DK_TRACE_LOG`). The DSP side uses `DK_STEP` of dk_trace.inc. */

const dk_module_def dk_module = {0};

const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def),
     .id = "__NAME__",
     .label = "__TITLE__",
     .short_label = "__SHORT__"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];

/* Values are knob units times 256. A second parameter is one more entry: each entry adds to the rows in [uses.*] of module.toml. */
const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "level",
     .unit = "__NAME__",
     .label = "Level",
     .short_label = "LEVEL",
     .max = 127 << 8,
     .def = 127 << 8},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];
