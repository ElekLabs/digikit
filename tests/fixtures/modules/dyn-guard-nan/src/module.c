/* The machine of test/dyn-guard-nan, declared by tables: one machine `guardnan` with one parameter and a page of one
   knob (a machine without a page has nothing to show). The render is the same body on both devices. The DSP symbols are _gn_render,
   _gn_note_on and _gn_desc (`dsp = "gn"` in module.toml). */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>

const dk_module_def dk_module = {0};

const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def),
     .id = "guardnan",
     .label = "NaN fixture",
     .short_label = "NAN"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "alpha",
     .unit = "guardnan",
     .label = "Nan alpha",
     .short_label = "ALPH",
     .max = 127 << 8,
     .def = 32 << 8},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];
