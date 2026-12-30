/* The effect of alexdorfler/freefx, declared by tables: one effect processor of a classic groovebox. TYPE picks one of 48 effects (two knob
   steps each, the numbers are in src/freefx.h), EDIT1 and EDIT2 are its two controls; the framework's MIX blends dry and wet (default 127).
   Saved kits keep the effect by module id + effect id: never rename either. */
#include <dk/core/module.h>
#include <dk/page/gen/page_consts.h>
#include <dk/page/page.h>
#include <dk/page/preset_list.h>
#include <dk/platform/declaration.h>
#include <dk/platform/parameters.h>
#include <dk_glyphs.h>

/* The fx service's click-flow setter for the framework's MIX word of the clicked effect (word 7);
   no header of the current SDK declares it yet. */
int32_t dk_fx_param_set(uint32_t word, int32_t raw);

/* The presets: a click on TYPE lists them, YES sets TYPE, EDIT1, EDIT2 and MIX (knob units; the words 0, 1, 2 and 7 of the effect). They are the recipes of the
   manual. */
typedef struct preset {
    const char *name;
    uint8_t type, edit1, edit2, mix;
} preset;
static const preset presets[] = {
    {"DUB ECHO", 32, 80, 70, 40},
    {"SLAPBACK", 4, 40, 30, 40},
    {"RHYTHM ECHO", 2, 64, 50, 30},
    {"SMALL ROOM", 38, 50, 90, 30},
    {"BIG HALL", 36, 90, 100, 35},
    {"STUTTER LOOP", 42, 80, 127, 127},
    {"OCTAVE LOOP", 44, 64, 40, 127},
    {"VINYL BRAKE", 52, 0, 64, 127},
    {"GATE SLICER", 48, 64, 100, 127},
    {"SLOW PHASER", 12, 20, 90, 60},
    {"JET FLANGER", 10, 30, 127, 60},
    {"RADIO", 86, 70, 40, 127},
    {"ACID FILTER", 76, 50, 100, 127},
    {"BUS GLUE", 20, 60, 40, 127},
    {"LO-FI", 24, 60, 60, 100},
    {"WARMTH", 58, 80, 70, 127},
    {"HIGH PASS ECHO", 34, 64, 60, 40},
    {"MOD DELAY", 6, 48, 50, 40},
    {"WASH", 40, 60, 60, 50},
    {"GRAIN", 8, 40, 64, 100},
    {"RING METAL", 14, 60, 64, 80},
    {"TALK BOX", 16, 40, 64, 127},
    {"OCTAVE DOWN", 18, 32, 127, 100},
    {"DRIVE", 22, 70, 60, 127},
    {"TELEPHONE", 88, 80, 50, 127},
    {"STEP SHUFFLE", 46, 30, 64, 127},
    {"JAG FILTER", 50, 64, 90, 127},
    {"TOUCH WAH", 56, 40, 90, 127},
    {"AUTO PAN", 66, 50, 100, 127},
    {"MG FILTER", 70, 64, 80, 127},
    {"THIN OUT", 80, 50, 40, 127},
    {"XY FLANGER", 62, 64, 70, 60}};
#define FFX_PRESETS (int32_t)(sizeof presets / sizeof presets[0])
#define FFX_WORD_MIX 7

static const char *preset_name(int32_t i)
{
    return presets[i].name;
}

static void preset_pick(int32_t index)
{
    const preset *q = &presets[index];
    static const char *const knobs[3] = {"type", "edit1", "edit2"};
    const uint8_t values[3] = {q->type, q->edit1, q->edit2};
    for (int32_t k = 0; k < 3; k++) {
        dk_param_id p;
        if (dk_param_find("alexdorfler/freefx", knobs[k], &p) == DK_OK)
            dk_param_set(p, 0, (int32_t)values[k] << 8);
    }
    dk_fx_param_set(FFX_WORD_MIX, (int32_t)q->mix << 8);
}

static dk_preset_list preset_list = DK_PRESET_LIST("FREEFX PRESET", FFX_PRESETS, preset_name, preset_pick);

static void type_click(void *arg, uint32_t track, int32_t value)
{
    (void)arg;
    (void)track;
    (void)value;
    dk_preset_list_open(&preset_list);
}

static int32_t init(dk_module_ctx *ctx)
{
    /* without core/ui a click on TYPE does nothing: the effect plays as before */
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
     .id = "freefx",
     .label = "Freefx",
     .short_label = "FFX",
     .routes = DK_ROUTE_MASTER | DK_ROUTE_SEND,
     .route_def = DK_ROUTE_MASTER,
     .flags = DK_EFFECT_MIX_SET,
     .mix_def = 127},
};
const uint32_t dk_module_effects_count = sizeof dk_module_effects / sizeof dk_module_effects[0];

/* 63.5 = 127 / 2: the type is the knob divided by 2, knob 95 and above is the last. The dsp values are
   the floats the routine reads; the knobs show percent. */
const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "type",
     .unit = "freefx",
     .label = "Type",
     .short_label = "TYPE",
     .glyph = &dk_glyph_fx_type_name, /* the effect's name in place of the knob */
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 63.5f,
     .dsp_def = 14.0f,
     .on_click = type_click}, /* a click lists the presets */
    {.size = sizeof(dk_parameter_def),
     .id = "edit1",
     .unit = "freefx",
     .label = "Edit 1",
     .short_label = "EDIT1",
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 1.0f,
     .dsp_def = 1.0f},
    {.size = sizeof(dk_parameter_def),
     .id = "edit2",
     .unit = "freefx",
     .label = "Edit 2",
     .short_label = "EDIT2",
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 1.0f,
     .dsp_def = 0.0f},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];