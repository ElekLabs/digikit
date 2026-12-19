/* The effect of alexdorfler/smash: three effect slots in a row, each with a type (FX, src/smash.h) and an amount (AMT), on the whole signal or on
   one of three bands (BAND); the framework's MIX blends dry and wet. Saved kits keep the effect by module id + effect id: never rename either. */
#include <dk/core/module.h>
#include <dk/gen/page_consts.h>
#include <dk/platform/ui.h>
#include <dk/page/preset_list.h>
#include <dk_glyphs.h>
#include "module_ids.h"
#include "smash.h"

/* The presets: a click on FX1 lists them, YES sets every knob. A type is its number in src/smash.h, an amount and MIX are knob units, BAND is 0 all,
   1 low, 2 mid, 3 high. GAIN 64 is 0 dB, 8 steps are 3 dB. */
typedef struct preset {
    const char *name;
    uint8_t fx1, amt1, fx2, amt2, fx3, amt3, band, mix;
} preset;
enum {
    OFF = SMASH_T_OFF,
    GAIN = SMASH_T_GAIN,
    SOFT = SMASH_T_SOFT,
    HARD = SMASH_T_HARD,
    FUZZ = SMASH_T_FUZZ,
    HALF = SMASH_T_HALF,
    FULL = SMASH_T_FULL,
    PHASE = SMASH_T_PHASE,
    FLANG = SMASH_T_FLANG,
    RING = SMASH_T_RING,
    RINGW = SMASH_T_RINGW,
    LPF = SMASH_T_FILTER,
    LPFR,
    LPFP,
    BPF,
    BPFR,
    BPFP,
    HPF,
    HPFR,
    HPFP
};
static const preset presets[] = {
    {"CLEAN", OFF, 0, OFF, 0, OFF, 0, 0, 127},
    {"SOFT GLUE", SOFT, 40, OFF, 0, OFF, 0, 0, 70},
    {"WARM DRIVE", GAIN, 80, SOFT, 64, LPF, 116, 0, 127},
    {"BEAT CRUNCH", HARD, 50, GAIN, 82, OFF, 0, 0, 90},
    {"BRICK", GAIN, 88, HARD, 90, GAIN, 92, 0, 127},
    {"FUZZ BOX", GAIN, 80, FUZZ, 60, GAIN, 84, 0, 127},
    {"FUZZ UNDER", FUZZ, 100, GAIN, 92, LPF, 100, 0, 50},
    {"BASS GRIT", SOFT, 110, HARD, 40, OFF, 0, 1, 127},
    {"MID BITE", FUZZ, 80, GAIN, 90, OFF, 0, 2, 100},
    {"TOP SIZZLE", FULL, 90, GAIN, 76, OFF, 0, 3, 100},
    {"OCTAVE UP", FULL, 127, SOFT, 60, OFF, 0, 0, 80},
    {"HALF TORN", HALF, 127, SOFT, 64, OFF, 0, 0, 100},
    {"FOLD SOFT", PHASE, 10, OFF, 0, OFF, 0, 0, 100},
    {"FOLD HARD", PHASE, 64, LPF, 100, OFF, 0, 0, 90},
    {"SHREDDER", PHASE, 110, HARD, 60, LPF, 96, 0, 110},
    {"RING TOUCH", RING, 30, OFF, 0, OFF, 0, 0, 64},
    {"ROBOT", RINGW, 20, SOFT, 90, OFF, 0, 0, 127},
    {"METAL", RINGW, 110, FUZZ, 50, GAIN, 78, 0, 90},
    {"DIRTY JET", SOFT, 90, FLANG, 70, OFF, 0, 0, 127},
    {"TIGHT TUBE", FLANG, 4, HARD, 70, GAIN, 84, 0, 110},
    {"RADIO", BPFR, 78, HARD, 80, GAIN, 88, 0, 127},
    {"PHONE FUZZ", FUZZ, 90, BPF, 80, GAIN, 104, 0, 127},
    {"ACID CLIP", LPFP, 70, SOFT, 100, OFF, 0, 0, 127},
    {"RUMBLE", LPFR, 44, HARD, 70, GAIN, 84, 0, 90},
    {"THIN SCREAM", HPFR, 84, FUZZ, 90, GAIN, 88, 0, 110},
    {"SUB KEEPER", HPF, 50, HARD, 90, GAIN, 88, 0, 64}};
#define SMASH_PRESETS (int32_t)(sizeof presets / sizeof presets[0])
#define SMASH_WORD_MIX 7
/* knob steps of a type and of a band, and the middle of a step */
#define TYPE_STEPS 6
#define BAND_STEPS 32

static const char *preset_name(int32_t i)
{
    return presets[i].name;
}

static int32_t type_knob(int32_t type)
{
    return (type * TYPE_STEPS + TYPE_STEPS / 2) << 8;
}

static void preset_pick(int32_t index)
{
    const preset *q = &presets[index];
    dk_fx_param_set(SMASH_FX1_WORD, type_knob(q->fx1));
    dk_fx_param_set(SMASH_AMT1_WORD, (int32_t)q->amt1 << 8);
    dk_fx_param_set(SMASH_FX2_WORD, type_knob(q->fx2));
    dk_fx_param_set(SMASH_AMT2_WORD, (int32_t)q->amt2 << 8);
    dk_fx_param_set(SMASH_FX3_WORD, type_knob(q->fx3));
    dk_fx_param_set(SMASH_AMT3_WORD, (int32_t)q->amt3 << 8);
    dk_fx_param_set(SMASH_BAND_WORD, (q->band * BAND_STEPS + BAND_STEPS / 2) << 8);
    dk_fx_param_set(SMASH_WORD_MIX, (int32_t)q->mix << 8);
}

static dk_preset_list preset_list = DK_PRESET_LIST("SMASH PRESET", SMASH_PRESETS, preset_name, preset_pick);

static void type_click(void *arg, uint32_t track)
{
    (void)arg;
    (void)track;
    dk_preset_list_open(&preset_list);
}

/* A slot's type knob: 21.1667 = 127 / 6. */
static dk_param *add_type(dk_page *p, const char *name, const char *label, float type)
{
    dk_param *q = dk_fx_page_add_param(p, name, label, DK_PERCENT, 0.0f, 127.0f / TYPE_STEPS, type + 0.5f);
    dk_fx_param_set_glyph(q, &dk_glyph_fx_smash_type);
    return q;
}

static int32_t init(dk_module_ctx *ctx)
{
    dk_fx *fx = dk_fx_add(ctx, DK_FX_ID_SMASH, "Smash", "SMA");
    dk_page *p = dk_fx_add_page(fx, "Smash", "SMA");
    dk_param *type = add_type(p, "Effect 1", "FX1", (float)SOFT);
    dk_fx_param_on_click(type, type_click, 0); /* a click lists the presets */
    dk_fx_page_add_param(p, "Amount 1", "AMT1", DK_PERCENT, 0.0f, 1.0f, 0.5f);
    add_type(p, "Effect 2", "FX2", (float)OFF);
    dk_fx_page_add_param(p, "Amount 2", "AMT2", DK_PERCENT, 0.0f, 1.0f, 0.5f);
    add_type(p, "Effect 3", "FX3", (float)OFF);
    dk_fx_page_add_param(p, "Amount 3", "AMT3", DK_PERCENT, 0.0f, 1.0f, 0.5f);
    dk_param *band = dk_fx_page_add_param(p, "Band", "BAND", DK_PERCENT, 0.0f, 127.0f / BAND_STEPS, 0.5f);
    dk_fx_param_set_glyph(band, &dk_glyph_fx_smash_band);
    /* the master only: the chain has two send rows, and freefx and tube take them */
    dk_fx_set_routes(fx, DK_ROUTE_MASTER, DK_ROUTE_MASTER);
    dk_fx_set_mix(fx, 127);
    /* without core/ui a click on FX1 does nothing: the effect plays as before */
    dk_preset_list_init(ctx, &preset_list);
    return DK_OK;
}

static void fini(dk_module_ctx *ctx)
{
    (void)ctx;
    dk_preset_list_fini(&preset_list);
}

const dk_module_def dk_module = {.init = init, .fini = fini};
