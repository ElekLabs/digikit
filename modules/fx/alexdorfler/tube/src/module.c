/* The effect of alexdorfler/tube: a valve stage for the master or a send, in the spirit of the groovebox valve output. GAIN drives it, LEVEL sets
   the output; the framework's MIX blends dry and wet. Saved kits keep the effect by module id + effect id: never rename either. */
#include <dk/core/module.h>
#include <dk/gen/page_consts.h>
#include <dk/platform/ui.h>
#include "module_ids.h"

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
static const char *preset_names[TUBE_PRESETS];
static dk_ui *g_ui;
static int32_t last_preset;

static void preset_pick(void *arg, int32_t index)
{
    (void)arg;
    if (index < 0 || index >= TUBE_PRESETS)
        return;
    last_preset = index;
    const preset *q = &presets[index];
    dk_fx_param_set(0, (int32_t)q->gain << 8);
    dk_fx_param_set(1, (int32_t)q->level << 8);
    dk_fx_param_set(TUBE_WORD_MIX, (int32_t)q->mix << 8);
    dk_ui_toast(g_ui, q->name);
}

static void gain_click(void *arg, uint32_t track)
{
    (void)arg;
    (void)track;
    dk_ui_choice_at(g_ui, "TUBE PRESET", preset_names, TUBE_PRESETS, last_preset, preset_pick, 0);
}

static int32_t init(dk_module_ctx *ctx)
{
    dk_fx *fx = dk_fx_add(ctx, DK_FX_ID_TUBE, "Tube", "TUB");
    dk_page *p = dk_fx_add_page(fx, "Tube", "TUB");
    dk_param *gain = dk_fx_page_add_param(p, "Gain", "GAIN", DK_PERCENT, 0.0f, 1.0f, 0.5f);
    dk_fx_param_on_click(gain, gain_click, 0); /* a click lists the presets */
    dk_fx_page_add_param(p, "Level", "LEV", DK_PERCENT, 0.0f, 1.27f, 1.0f);
    dk_fx_set_routes(fx, DK_ROUTE_MASTER | DK_ROUTE_SEND, DK_ROUTE_MASTER);
    dk_fx_set_mix(fx, 127);
    for (int32_t i = 0; i < TUBE_PRESETS; i++)
        preset_names[i] = presets[i].name;
    /* without core/ui a click on GAIN does nothing: the effect plays as before */
    if (dk_ui_open(ctx, &g_ui) != DK_OK)
        g_ui = 0;
    return DK_OK;
}

static void fini(dk_module_ctx *ctx)
{
    (void)ctx;
    g_ui = 0;
}

const dk_module_def dk_module = {.init = init, .fini = fini};
