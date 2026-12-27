/* The machine of test/sine, declared by tables: one machine `sine` with one level parameter and a page of one knob.
   The DSP symbols are _sn_render, _sn_note_on and _sn_desc (`dsp = "sn"` in module.toml). */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>

const dk_module_def dk_module = {0};

const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def), .id = "sine", .label = "Sine", .short_label = "SIN"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "level",
     .unit = "sine",
     .label = "Level",
     .short_label = "LEVEL",
     .max = 127 << 8,
     .def = 127 << 8},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];

/* the knob page, with a tab of its own */
const dk_page_def dk_module_pages[] = {
    {.size = sizeof(dk_page_def), .unit = "sine", .label = "Sine", .short_label = "SINE"},
};
const uint32_t dk_module_pages_count = sizeof dk_module_pages / sizeof dk_module_pages[0];
