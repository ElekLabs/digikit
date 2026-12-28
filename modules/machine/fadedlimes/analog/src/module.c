/* The machine of fadedlimes/analog, declared by tables: one machine `analog` with four parameters. The DSP reads the words in this
   order: DETUNE, WAVE, SUB, FOLD (src/dsp/analog.s); its symbols are _va_render, _va_note_on and _va_desc (`dsp = "va"` in module.toml).
   TUNE (0xca) and LEV (0xd1) are the stock rows. The four parameters take the device list's first four positions: 1, 2, 4, 5. */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>
#include <dk_glyphs.h>

const dk_module_def dk_module = {0};

const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def), .id = "analog", .label = "Analog", .short_label = "ANA"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "det",
     .unit = "analog",
     .label = "Detune",
     .short_label = "DET",
     .glyph = &dk_glyph_pitch_detune,
     .max = 127 << 8,
     .def = 40 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "wave",
     .unit = "analog",
     .label = "Wave",
     .short_label = "WAVE",
     .glyph = &dk_glyph_wave_saw_pulse,
     .max = 127 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "sub",
     .unit = "analog",
     .label = "Sub",
     .short_label = "SUB",
     .glyph = &dk_glyph_tone_sub_fold,
     .max = 127 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "fold",
     .unit = "analog",
     .label = "Fold",
     .short_label = "FOLD",
     .glyph = &dk_glyph_tone_fold,
     .max = 127 << 8},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];

/* the knob page, with texts of its own */
const dk_page_def dk_module_pages[] = {
    {.size = sizeof(dk_page_def), .unit = "analog", .label = "Analog", .short_label = "ANALOG"},
};
const uint32_t dk_module_pages_count = sizeof dk_module_pages / sizeof dk_module_pages[0];
