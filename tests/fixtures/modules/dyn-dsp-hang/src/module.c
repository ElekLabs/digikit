/* The machine of test/dyn-dsp-hang, declared by tables: one machine `hang` without parameters.
   The DSP symbols are _hg_render, _hg_note_on and _hg_desc (`dsp = "hg"` in module.toml). */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>

const dk_module_def dk_module = {0};

const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def), .id = "hang", .label = "Hang", .short_label = "HNG"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];
