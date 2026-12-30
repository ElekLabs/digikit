/* test/glyph-params: a machine with two params. LEVEL draws the default set's filter/cutoff glyph in its cell in place of the stock knob; PLAIN keeps the stock knob. The voices do
   nothing (the SHARC symbols are _gmach_render, _gmach_note_on and _gmach_desc; the peer voice's are the same without the underscore). */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>
#include <dk/page/gen/page_consts.h>
#include <dk_glyphs.h>

const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def), .id = "gmach", .label = "Glyphs", .short_label = "GLY"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "level",
     .unit = "gmach",
     .label = "Level",
     .short_label = "LEVEL",
     .glyph = &dk_glyph_filter_cutoff,
     .max = 127 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "plain",
     .unit = "gmach",
     .label = "Plain",
     .short_label = "PLAIN",
     .max = 127 << 8,
     .def = 64 << 8},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];

const dk_module_def dk_module = {0};
