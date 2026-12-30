/* test/demo-fx: an effect declared from the parameter table of src/fxdemo.h (one table, read here to register and in src/page.c to draw the host stories' design). On the device the effect
   is on the stock FX page: the MIX knob is the framework's (its default from the table), the other rows of the table are the knobs of the effect's page, in order. The effect starts as an
   insert on the master and can be switched to a send (DK_ROUTE_MASTER | DK_ROUTE_SEND). Until fx step F6 adds an FX canvas hook the page is not drawn by the module. */
#include <stdint.h>
#include <dk/core/module.h>
#include <dk/platform/declaration.h>
#include <dk_glyphs.h>
#include "fxdemo.h"

/* The glyphs the table names: a module links the glyphs its sources spell, so this list holds the glyphs of the ids of src/page.c; `init` checks that it covers every id of the table. */
const dk_glyph *fxdemo_glyph(const char *id)
{
    static const struct {
        const char *id;
        const dk_glyph *glyph;
    } glyphs[] = {
        {"fx/delay", &dk_glyph_fx_delay},   {"fx/feedback", &dk_glyph_fx_feedback},
        {"fx/mix", &dk_glyph_fx_mix},       {"wave/saw", &dk_glyph_wave_saw},
        {"wave/sine", &dk_glyph_wave_sine}, {"wave/square", &dk_glyph_wave_square},
        {"wave/tri", &dk_glyph_wave_tri},
    };
    for (uint32_t i = 0; id && i < sizeof glyphs / sizeof glyphs[0]; i++) {
        const char *a = glyphs[i].id;
        const char *b = id;
        while (*a && *a == *b) {
            a++;
            b++;
        }
        if (*a == *b)
            return glyphs[i].glyph;
    }
    return 0;
}

/* The values of `fxdemo_params` (src/page.c) as the device takes them: the MIX row is the framework's knob (its default), the others are knobs of the effect's page, in order. */
const dk_effect_def dk_module_effects[] = {
    {.size = sizeof(dk_effect_def),
     .id = "echo",
     .label = "Demo Echo",
     .short_label = "ECH",
     .routes = DK_ROUTE_MASTER | DK_ROUTE_SEND,
     .route_def = DK_ROUTE_MASTER,
     .mix_def = 127,
     .flags = DK_EFFECT_MIX_SET},
};
const uint32_t dk_module_effects_count = sizeof dk_module_effects / sizeof dk_module_effects[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "time",
     .unit = "echo",
     .label = "Time",
     .short_label = "TIME",
     .glyph = &dk_glyph_fx_delay,
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 127.0f,
     .dsp_def = 64.0f},
    {.size = sizeof(dk_parameter_def),
     .id = "feedback",
     .unit = "echo",
     .label = "Feedback",
     .short_label = "FDBK",
     .glyph = &dk_glyph_fx_feedback,
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 127.0f,
     .dsp_def = 40.0f},
    {.size = sizeof(dk_parameter_def),
     .id = "mode",
     .unit = "echo",
     .label = "Mode",
     .short_label = "MODE",
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 3.0f,
     .dsp_def = 0.0f},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];

static int32_t init(dk_module_ctx *ctx)
{
    (void)ctx;
    return dk_table_glyphs_known(fxdemo_glyph, fxdemo_params, FXDEMO_PARAMS) != 0 ? DK_E_FORMAT
                                                                                  : DK_OK;
}

const dk_module_def dk_module = {.init = init};
