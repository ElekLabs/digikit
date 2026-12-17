/* The effect of alexdorfler/freefx: one effect processor of a classic groovebox. TYPE picks one of 48 effects (two knob steps each, the numbers
   are in src/freefx.h), EDIT1 and EDIT2 are its two controls; the framework's MIX blends dry and wet. Saved kits keep the effect by module id + effect
   id: never rename either. */
#include <dk/core/module.h>
#include <dk/gen/page_consts.h>
#include <dk/platform/ui.h>
#include <dk_glyphs.h>
#include "module_ids.h"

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
static const char *preset_names[FFX_PRESETS];
static dk_ui *g_ui;
static int32_t last_preset;

static void preset_pick(void *arg, int32_t index)
{
    (void)arg;
    if (index < 0 || index >= FFX_PRESETS)
        return;
    last_preset = index;
    const preset *q = &presets[index];
    dk_fx_param_set(0, (int32_t)q->type << 8);
    dk_fx_param_set(1, (int32_t)q->edit1 << 8);
    dk_fx_param_set(2, (int32_t)q->edit2 << 8);
    dk_fx_param_set(FFX_WORD_MIX, (int32_t)q->mix << 8);
    dk_ui_toast(g_ui, q->name);
}

static void type_click(void *arg, uint32_t track)
{
    (void)arg;
    (void)track;
    dk_ui_choice_at(g_ui, "FREEFX PRESET", preset_names, FFX_PRESETS, last_preset, preset_pick, 0);
}

static int32_t init(dk_module_ctx *ctx)
{
    dk_fx *fx = dk_fx_add(ctx, DK_FX_ID_FREEFX, "Freefx", "FFX");
    dk_page *p = dk_fx_add_page(fx, "Freefx", "FFX");
    /* 63.5 = 127 / 2: the type is the knob divided by 2, knob 95 and above is the last */
    dk_param *type = dk_fx_page_add_param(p, "Type", "TYPE", DK_PERCENT, 0.0f, 63.5f, 14.0f);
    dk_fx_param_set_glyph(type, &dk_glyph_fx_type_name); /* the effect's name in place of the knob */
    dk_fx_param_on_click(type, type_click, 0); /* a click lists the presets */
    dk_fx_page_add_param(p, "Edit 1", "EDIT1", DK_PERCENT, 0.0f, 1.0f, 1.0f);
    dk_fx_page_add_param(p, "Edit 2", "EDIT2", DK_PERCENT, 0.0f, 1.0f, 0.0f);
    dk_fx_set_routes(fx, DK_ROUTE_MASTER | DK_ROUTE_SEND, DK_ROUTE_MASTER);
    dk_fx_set_mix(fx, 127);
    for (int32_t i = 0; i < FFX_PRESETS; i++)
        preset_names[i] = presets[i].name;
    /* without core/ui a click on TYPE does nothing: the effect plays as before */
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
