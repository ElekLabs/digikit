/* The machine of alexdorfler/tekk — a kick drum synth ported from TSS Kickforge, declared by tables: one machine `tekk` with six
   parameters (the Digitakt II knob limit) on its knob page: DECAY, TONE, DRIVE, SUB, PUNCH, LEVEL. The DSP symbols are
   _tekk_render, _tekk_note_on and _tekk_desc of src/dsp/tekk.s; the adapter passes the parameter
   words in this order via R12 (word 0 = DECAY ... word 5 = LEVEL, each 0 .. 0x7f00 = UI 0 .. 127). */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>
#include <dk_glyphs.h>

const dk_module_def dk_module = {0};

const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def), .id = "tekk", .label = "Tekk", .short_label = "TEKK"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "decay",
     .unit = "tekk",
     .label = "Decay",
     .short_label = "DECAY",
     .glyph = &dk_glyph_env_decay,
     .max = 127 << 8,
     .def = 64 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "tone",
     .unit = "tekk",
     .label = "Tone",
     .short_label = "TONE",
     .glyph = &dk_glyph_tone_bright,
     .max = 127 << 8,
     .def = 80 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "drive",
     .unit = "tekk",
     .label = "Drive",
     .short_label = "DRIVE",
     .max = 127 << 8,
     .def = 40 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "sub",
     .unit = "tekk",
     .label = "Sub",
     .short_label = "SUB",
     .glyph = &dk_glyph_tone_softness,
     .max = 127 << 8,
     .def = 50 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "punch",
     .unit = "tekk",
     .label = "Punch",
     .short_label = "PUNCH",
     .glyph = &dk_glyph_voice_pick,
     .max = 127 << 8,
     .def = 60 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "level",
     .unit = "tekk",
     .label = "Level",
     .short_label = "LEVEL",
     .max = 127 << 8,
     .def = 100 << 8},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];