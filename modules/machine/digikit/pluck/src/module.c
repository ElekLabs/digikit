/* The machine of digikit/pluck, declared by tables: one machine `pluck` with four parameters. The DSP reads the words in the order of
   the parameters: DECAY, PICK, BRIGHT, COLOR (src/dsp/pluck.s); its symbols are _pk_render, _pk_note_on and _pk_desc (`dsp = "pk"` in
   module.toml). */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>
#include <dk_glyphs.h>

const dk_module_def dk_module = {0};

const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def), .id = "pluck", .label = "Pluck", .short_label = "PLK"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "decay",
     .unit = "pluck",
     .label = "Decay",
     .short_label = "DECAY",
     .glyph = &dk_glyph_env_decay,
     .max = 127 << 8,
     .def = 64 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "pick",
     .unit = "pluck",
     .label = "Pick position",
     .short_label = "PICK",
     .glyph = &dk_glyph_voice_pick,
     .max = 127 << 8,
     .def = 32 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "bright",
     .unit = "pluck",
     .label = "Brightness",
     .short_label = "BRIGHT",
     .glyph = &dk_glyph_tone_bright,
     .max = 127 << 8,
     .def = 80 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "color",
     .unit = "pluck",
     .label = "Excitation colour",
     .short_label = "COLOR",
     .glyph = &dk_glyph_tone_softness,
     .max = 127 << 8,
     .def = 40 << 8},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];

/* the knob page, with a tab of its own */
const dk_page_def dk_module_pages[] = {
    {.size = sizeof(dk_page_def), .unit = "pluck", .label = "Pluck", .short_label = "PLUCK"},
};
const uint32_t dk_module_pages_count = sizeof dk_module_pages / sizeof dk_module_pages[0];
