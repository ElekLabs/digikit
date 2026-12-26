/* test/declared-tables: two settings in the parameter table, as the ColdFire compiler lays them out. */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>

const dk_module_def dk_module = {0};

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "mode",
     .label = "Mode",
     .short_label = "MODE",
     .max = 3 << 8,
     .scope = DK_SCOPE_KIT},
    {.size = sizeof(dk_parameter_def),
     .id = "amount",
     .label = "Amount",
     .short_label = "AMT",
     .max = 127 << 8,
     .def = 64 << 8,
     .scope = DK_SCOPE_TRACK},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];
