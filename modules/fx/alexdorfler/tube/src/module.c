/* The effect of alexdorfler/tube, declared by tables: a valve stage for the master or a send, in the spirit of the groovebox valve output.
   GAIN drives it, LEVEL sets the output; the framework's MIX blends dry and wet (default 127). Saved kits keep the effect by module id +
   effect id: never rename either. */
#include <dk/core/module.h>
#include <dk/page/gen/page_consts.h>
#include <dk/page/preset_list.h>
#include <dk/platform/declaration.h>
#include <dk/platform/parameters.h>
#include <dk/page/page.h>

/* The fx service's click-flow setter for the framework's MIX word of the clicked effect (word 7);
   no header of the current SDK declares it yet. */
int32_t dk_fx_param_set(uint32_t word, int32_t raw);

/* The presets: a click on GAIN lists them, YES sets GAIN, LEV and MIX (knob units; the words 0, 1 and 7 of the effect). LEV 100 is 1.00. */
typedef struct preset {
    const char *name;
    uint8_t gain, level, mix;
} preset;
static const preset presets[] = {
    {"CLEAN", 0, 100, 127},
    {"WARM TOUCH", 25, 100, 127},
    {"GLUE", 40, 95, 127},
    {"WARM BUS", 50, 90, 127},
    {"HALF BLEND", 64, 100, 64},
    {"SUBTLE BLEND", 64, 100, 40},
    {"LOUD BUS", 64, 110, 127},
    {"QUIET DRIVE", 100, 70, 127},
    {"FULL VALVE", 127, 80, 127},
    {"HOT VALVE", 127, 100, 127},
    {"PARALLEL HEAT", 127, 90, 64},
    {"SEND WARMTH", 90, 100, 127},
    {"BREATH", 10, 100, 127},
    {"SOFT GLOW", 35, 100, 127},
    {"TAPE FEEL", 55, 95, 127},
    {"DRUM PUNCH", 75, 95, 127},
    {"DRIVE BLEND", 100, 100, 50},
    {"MAX GLUE", 110, 85, 127},
    {"WARM BLEND", 90, 100, 80},
    {"SEND HEAT", 127, 95, 127}};
#define TUBE_PRESETS (int32_t)(sizeof presets / sizeof presets[0])
#define TUBE_WORD_MIX 7

static const char *preset_name(int32_t i)
{
    return presets[i].name;
}

static void preset_pick(int32_t index)
{
    const preset *q = &presets[index];
    static const char *const knobs[2] = {"gain", "level"};
    for (int32_t k = 0; k < 2; k++) {
        dk_param_id p;
        if (dk_param_find("alexdorfler/tube", knobs[k], &p) == DK_OK)
            dk_param_set(p, 0, (int32_t)(k ? q->level : q->gain) << 8);
    }
    dk_fx_param_set(TUBE_WORD_MIX, (int32_t)q->mix << 8);
}

static dk_preset_list preset_list = DK_PRESET_LIST("TUBE PRESET", TUBE_PRESETS, preset_name, preset_pick);

static void gain_click(void *arg, uint32_t track, int32_t value)
{
    (void)arg;
    (void)track;
    (void)value;
    dk_preset_list_open(&preset_list);
}

static int32_t init(dk_module_ctx *ctx)
{
    /* without core/ui a click on GAIN does nothing: the effect plays as before */
    dk_preset_list_init(ctx, &preset_list);
    return DK_OK;
}

static void fini(dk_module_ctx *ctx)
{
    (void)ctx;
    dk_preset_list_fini(&preset_list);
}

const dk_module_def dk_module = {.init = init, .fini = fini};

const dk_effect_def dk_module_effects[] = {
    {.size = sizeof(dk_effect_def),
     .id = "tube",
     .label = "Tube",
     .short_label = "TUB",
     .routes = DK_ROUTE_MASTER | DK_ROUTE_SEND,
     .route_def = DK_ROUTE_MASTER,
     .flags = DK_EFFECT_MIX_SET,
     .mix_def = 127},
};
const uint32_t dk_module_effects_count = sizeof dk_module_effects / sizeof dk_module_effects[0];

const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "gain",
     .unit = "tube",
     .label = "Gain",
     .short_label = "GAIN",
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 1.0f,
     .dsp_def = 0.5f,
     .on_click = gain_click}, /* a click lists the presets */
    {.size = sizeof(dk_parameter_def),
     .id = "level",
     .unit = "tube",
     .label = "Level",
     .short_label = "LEV",
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 1.27f,
     .dsp_def = 1.0f},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];