/* The machine of test/machine-minimal: one machine, one page and a parameter on 6 knob positions. Parameter k (from 1) has the range 0 .. 100 + k and the default
   10 + k, so that no two rows are alike and a row that took another row's words shows. */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>

const dk_module_def dk_module = {0};

const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def), .id = "minimal", .label = "Minimal", .short_label = "MIN"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "k1",
     .unit = "minimal",
     .label = "Knob 1",
     .short_label = "K1",
     .max = 101 << 8,
     .def = 11 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "k2",
     .unit = "minimal",
     .label = "Knob 2",
     .short_label = "K2",
     .max = 102 << 8,
     .def = 12 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "k3",
     .unit = "minimal",
     .label = "Knob 3",
     .short_label = "K3",
     .max = 103 << 8,
     .def = 13 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "k4",
     .unit = "minimal",
     .label = "Knob 4",
     .short_label = "K4",
     .max = 104 << 8,
     .def = 14 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "k5",
     .unit = "minimal",
     .label = "Knob 5",
     .short_label = "K5",
     .max = 105 << 8,
     .def = 15 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "k6",
     .unit = "minimal",
     .label = "Knob 6",
     .short_label = "K6",
     .max = 106 << 8,
     .def = 16 << 8},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];
