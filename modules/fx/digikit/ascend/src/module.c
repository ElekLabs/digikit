/* The effect of digikit/ascend, declared by tables: one send effect `ascend` with four knobs, in the order of its DSP words. */
#include <dk/core/module.h>
#include <dk/page/gen/page_consts.h>
#include <dk/platform/declaration.h>
#include <dk_glyphs.h>

const dk_module_def dk_module = {0};

const dk_effect_def dk_module_effects[] = {
    {.size = sizeof(dk_effect_def),
     .id = "ascend",
     .label = "Ascend",
     .short_label = "ASC",
     .routes = DK_ROUTE_SEND,
     .route_def = DK_ROUTE_SEND},
};
const uint32_t dk_module_effects_count = sizeof dk_module_effects / sizeof dk_module_effects[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "rate",
     .unit = "ascend",
     .label = "Sweep Rate",
     .short_label = "RATE",
     .glyph = &dk_glyph_fx_rate,
     .display = DK_PERCENT,
     .dsp_min = 0.04f,
     .dsp_max = 0.30f,
     .dsp_def = 0.10f},
    {.size = sizeof(dk_parameter_def),
     .id = "dir",
     .unit = "ascend",
     .label = "Sweep Direction",
     .short_label = "DIR",
     .glyph = &dk_glyph_fx_sweep_dir,
     .display = DK_BIPOLAR,
     .dsp_min = -64.0f,
     .dsp_max = 63.0f,
     .dsp_def = 63.0f},
    {.size = sizeof(dk_parameter_def),
     .id = "dens",
     .unit = "ascend",
     .label = "Notch Density",
     .short_label = "DENS",
     .glyph = &dk_glyph_fx_notch_density,
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 1.0f,
     .dsp_def = 0.5f},
    {.size = sizeof(dk_parameter_def),
     .id = "depth",
     .unit = "ascend",
     .label = "Notch Depth",
     .short_label = "DEPTH",
     .glyph = &dk_glyph_filter_notch_depth,
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 1.0f,
     .dsp_def = 0.45f},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];
