/* The machine of fadedlimes/bd, declared by tables: one machine `bd` with four parameters. The DSP reads the words in this
   order: BEND, INDEX, RATIO, NOISE (src/dsp/bd.s).
   TUNE (slot 0) is the kick's note. The parameters take the first positions of the device's param_slots list:
   1, 2 and 4 on the Digitakt II. */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>
#include <dk_glyphs.h>

const dk_module_def dk_module = {0};

const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def), .id = "bd", .label = "Bass Drum", .short_label = "BD"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "bend",
     .unit = "bd",
     .label = "Bend",
     .short_label = "BEND",
     .glyph = &dk_glyph_pitch_bend_amount,
     .max = 127 << 8,
     .def = 64 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "index",
     .unit = "bd",
     .label = "FM Index",
     .short_label = "INDEX",
     .glyph = &dk_glyph_tone_fm,
     .max = 127 << 8,
     .def = 32 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "ratio",
     .unit = "bd",
     .label = "Ratio",
     .short_label = "RATIO",
     .glyph = &dk_glyph_tone_ratio,
     .max = 127 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "noise",
     .unit = "bd",
     .label = "Noise",
     .short_label = "NOISE",
     .max = 127 << 8},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];

/* the knob page, with texts of its own */
const dk_page_def dk_module_pages[] = {
    {.size = sizeof(dk_page_def), .unit = "bd", .label = "BASS DRUM", .short_label = "BD"},
};
const uint32_t dk_module_pages_count = sizeof dk_module_pages / sizeof dk_module_pages[0];
