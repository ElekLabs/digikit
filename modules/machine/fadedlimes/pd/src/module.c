/* The machine of fadedlimes/pd, declared by tables: one machine `pd` with four parameters. The DSP reads the words in this
   order: AMOUNT, CURVE, DETUNE, FOLD (src/dsp/pd.s).
   SAMPLE's TUNE (0xca) and LEV (0xd1) are at the ends. The DSP reads params[i] from the knob at param_slots[i]
   (Digitakt II 1.17 and Digitone II 1.12: 1, 2, 4, 5). */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>
#include <dk_glyphs.h>

const dk_module_def dk_module = {0};

const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def), .id = "pd", .label = "Phase Dist", .short_label = "PD"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "pd",
     .unit = "pd",
     .label = "Distortion",
     .short_label = "PD",
     .glyph = &dk_glyph_tone_pd,
     .max = 127 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "curve",
     .unit = "pd",
     .label = "Curve",
     .short_label = "CURVE",
     .glyph = &dk_glyph_tone_pd_curve,
     .max = 127 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "det",
     .unit = "pd",
     .label = "Detune",
     .short_label = "DET",
     .glyph = &dk_glyph_pitch_detune,
     .max = 127 << 8,
     .def = 40 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "fold",
     .unit = "pd",
     .label = "Fold",
     .short_label = "FOLD",
     .glyph = &dk_glyph_tone_fold,
     .max = 127 << 8},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];

/* the knob page, with texts of its own */
const dk_page_def dk_module_pages[] = {
    {.size = sizeof(dk_page_def), .unit = "pd", .label = "PHASE DIST", .short_label = "PD"},
};
const uint32_t dk_module_pages_count = sizeof dk_module_pages / sizeof dk_module_pages[0];
