/* The effect of freqshift, declared by tables: one effect `fshift`. Its DSP symbols are _fs_process and _fs_desc
   (`dsp = "fs"` in module.toml).
   Saved kits keep the effect by module id + effect id: never rename either.
   The page comes after CHO in the FX view, with the framework's MIX knob. The effect starts as a send effect:
   a send has no dry path of its own, so MIX is the return level and starts at 127 (0 would add nothing).
   The user may move it to the master; there MIX 127 is the fully shifted sound. MIX is one value for both routes.
   SHIFT is bipolar: the shown value -64 .. +63 is the float the routine reads. 0 is no shift; |v| = 1 is about 0.1 Hz,
   the ends are about +-2 kHz, exponential in between (the table is in docs/findings/54-module-cookbook.md). */
#include <dk/core/module.h>
#include <dk/platform/declaration.h>
#include <dk_glyphs.h>
#include <dk/page/gen/page_consts.h>

const dk_module_def dk_module = {0};

const dk_effect_def dk_module_effects[] = {
    {.size = sizeof(dk_effect_def),
     .id = "fshift",
     .label = "Freq Shifter",
     .short_label = "FSH",
     .routes = DK_ROUTE_SEND | DK_ROUTE_MASTER,
     .route_def = DK_ROUTE_SEND},
};
const uint32_t dk_module_effects_count = sizeof dk_module_effects / sizeof dk_module_effects[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "shift",
     .unit = "fshift",
     .label = "Freq Shift",
     .short_label = "SHIFT",
     .glyph = &dk_glyph_fx_freqshift,
     .display = DK_BIPOLAR,
     .dsp_min = -64.0f,
     .dsp_max = 63.0f,
     .dsp_def = 0.0f},
    {.size = sizeof(dk_parameter_def),
     .id = "spread",
     .unit = "fshift",
     .label = "Stereo Spread",
     .short_label = "SPREAD",
     .glyph = &dk_glyph_fx_spread,
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 8.0f,
     .dsp_def = 0.0f},
    {.size = sizeof(dk_parameter_def),
     .id = "drift",
     .unit = "fshift",
     .label = "Drift Depth",
     .short_label = "DRIFT",
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 4.0f,
     .dsp_def = 0.0f},
    {.size = sizeof(dk_parameter_def),
     .id = "rate",
     .unit = "fshift",
     .label = "Drift Rate",
     .short_label = "RATE",
     .glyph = &dk_glyph_fx_rate,
     .display = DK_PERCENT,
     .dsp_min = 0.03125f,
     .dsp_max = 0.125f,
     .dsp_def = 0.0625f},
    {.size = sizeof(dk_parameter_def),
     .id = "feedback",
     .unit = "fshift",
     .label = "Feedback",
     .short_label = "FDBK",
     .glyph = &dk_glyph_fx_feedback,
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 0.8f,
     .dsp_def = 0.0f},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];
