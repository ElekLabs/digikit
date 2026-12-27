/* The machines of test/cal-kernels, declared by tables: five machines with no parameter and no page, one kernel each.
   The DSP symbols are _ka_*, _kd_*, _km_*, _kb_* and _kx_* (`dsp` in module.toml). */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>

const dk_module_def dk_module = {0};

const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def), .id = "alu", .label = "Cal ALU", .short_label = "KAL"},
    {.size = sizeof(dk_machine_def), .id = "dm", .label = "Cal DM", .short_label = "KDM"},
    {.size = sizeof(dk_machine_def), .id = "mem", .label = "Cal MEM", .short_label = "KMM"},
    {.size = sizeof(dk_machine_def), .id = "branch", .label = "Cal BRANCH", .short_label = "KBR"},
    {.size = sizeof(dk_machine_def), .id = "mix", .label = "Cal MIX", .short_label = "KMX"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];
