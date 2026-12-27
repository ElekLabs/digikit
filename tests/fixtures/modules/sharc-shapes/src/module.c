/* The machine of test/sharc-shapes, declared by tables: one machine `probe` whose one parameter PROBE picks the
   instruction or loop shape the DSP runs (see src/dsp/sharc_shapes.s). The DSP symbols are _sh_render, _sh_note_on and _sh_desc
   (`dsp = "sh"` in module.toml). */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>

const dk_module_def dk_module = {0};

const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def), .id = "probe", .label = "Shapes", .short_label = "SHP"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "probe",
     .unit = "probe",
     .label = "Probe",
     .short_label = "PROBE",
     .max = 127 << 8},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];

/* the knob page, with texts of its own */
const dk_page_def dk_module_pages[] = {
    {.size = sizeof(dk_page_def), .unit = "probe", .label = "Shapes", .short_label = "SHAPES"},
};
const uint32_t dk_module_pages_count = sizeof dk_module_pages / sizeof dk_module_pages[0];
