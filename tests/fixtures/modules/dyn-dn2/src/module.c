/* The machine of test/dyn-dn2, declared by tables: machine `dyn_pluck` with one page of four knobs. The DSP is
   test/sine's (`dsp = "sn"` in module.toml): it reads parameter word 0 only, the other three words are not read. */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>

const dk_module_def dk_module = {0};

const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def), .id = "dyn_pluck", .label = "DynSyn", .short_label = "DSY"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "alpha",
     .unit = "dyn_pluck",
     .label = "Dyn Alpha",
     .short_label = "ALPH",
     .max = 127 << 8,
     .def = 32 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "beta",
     .unit = "dyn_pluck",
     .label = "Dyn Beta",
     .short_label = "BETA",
     .max = 63 << 8,
     .def = 16 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "gamma",
     .unit = "dyn_pluck",
     .label = "Dyn Gamma",
     .short_label = "GAMA",
     .min = 1 << 8,
     .max = 127 << 8,
     .def = 112 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "delta",
     .unit = "dyn_pluck",
     .label = "Dyn Delta",
     .short_label = "DELT",
     .max = 127 << 8,
     .def = 64 << 8},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];

/* the knob page, with texts of its own */
const dk_page_def dk_module_pages[] = {
    {.size = sizeof(dk_page_def), .unit = "dyn_pluck", .label = "Dyn Synth", .short_label = "DYN"},
};
const uint32_t dk_module_pages_count = sizeof dk_module_pages / sizeof dk_module_pages[0];
