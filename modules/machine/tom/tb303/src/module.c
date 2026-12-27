/* The machine of tom/tb303, declared by tables: one machine `tb303` with six parameters. The DSP reads the words in this
   order: WAVE, ACC, CUT, RES, ENV, DEC (src/dsp/tb303.s); its symbols start with `_tb_` (`dsp = "tb"` in module.toml). On the Digitakt II they take
   knobs 1, 2, 4, 5, 6 and 7; DEC on knob 7 (LEV) gives the track a fixed level. */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>
#include <dk_glyphs.h>

const dk_module_def dk_module = {0};

const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def), .id = "tb303", .label = "TB303", .short_label = "303"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "wave",
     .unit = "tb303",
     .label = "Wave",
     .short_label = "WAVE",
     .glyph = &dk_glyph_wave_saw_square,
     .max = 1 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "accent",
     .unit = "tb303",
     .label = "Accent",
     .short_label = "ACC",
     .max = 127 << 8,
     .def = 127 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "cutoff",
     .unit = "tb303",
     .label = "Cutoff",
     .short_label = "CUT",
     .glyph = &dk_glyph_filter_cutoff,
     .max = 127 << 8,
     .def = 64 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "resonance",
     .unit = "tb303",
     .label = "Resonance",
     .short_label = "RES",
     .glyph = &dk_glyph_filter_resonance,
     .max = 127 << 8,
     .def = 64 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "env-mod",
     .unit = "tb303",
     .label = "Env Mod",
     .short_label = "ENV",
     .max = 127 << 8,
     .def = 64 << 8},
    {.size = sizeof(dk_parameter_def),
     .id = "decay",
     .unit = "tb303",
     .label = "Decay",
     .short_label = "DEC",
     .glyph = &dk_glyph_env_decay,
     .max = 127 << 8,
     .def = 64 << 8},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];
