/* The effect of alexdorfler/smash, declared by tables: three effect slots in a row, each with a type (FX, src/smash.h) and an amount (AMT), on
   the whole signal or on one of three bands (BAND); the framework's MIX blends dry and wet (default 127). Saved kits keep the effect by module
   id + effect id: never rename either. */
#include <dk/core/module.h>
#include <dk/page/gen/page_consts.h>
#include <dk/page/page.h>
#include <dk/page/preset_list.h>
#include <dk/platform/declaration.h>
#include <dk/platform/parameters.h>
#include <dk_glyphs.h>
#include "smash.h"

/* The fx service's click-flow setter for the framework's MIX word of the clicked effect (word 7);
   no header of the current SDK declares it yet. */
int32_t dk_fx_param_set(uint32_t word, int32_t raw);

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
    static const char *const knobs[7] = {"fx1", "amt1", "fx2", "amt2", "fx3", "amt3", "band"};
    const int32_t values[7] = {type_knob(q->fx1),       (int32_t)q->amt1 << 8,
                               type_knob(q->fx2),       (int32_t)q->amt2 << 8,
                               type_knob(q->fx3),       (int32_t)q->amt3 << 8,
                               (q->band * BAND_STEPS + BAND_STEPS / 2) << 8};
    for (int32_t k = 0; k < 7; k++) {
        dk_param_id p;
        if (dk_param_find("alexdorfler/smash", knobs[k], &p) == DK_OK)
            dk_param_set(p, 0, values[k]);
    }
    dk_fx_param_set(SMASH_WORD_MIX, (int32_t)q->mix << 8);
}

static dk_preset_list preset_list = DK_PRESET_LIST("SMASH PRESET", SMASH_PRESETS, preset_name, preset_pick);

static void type_click(void *arg, uint32_t track, int32_t value)
{
    (void)arg;
    (void)track;
    (void)value;
    dk_preset_list_open(&preset_list);
}

static int32_t init(dk_module_ctx *ctx)
{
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

const dk_effect_def dk_module_effects[] = {
    {.size = sizeof(dk_effect_def),
     .id = "smash",
     .label = "Smash",
     .short_label = "SMA",
     /* the master only: the chain has two send rows, and freefx and tube take them */
     .routes = DK_ROUTE_MASTER,
     .route_def = DK_ROUTE_MASTER,
     .flags = DK_EFFECT_MIX_SET,
     .mix_def = 127},
};
const uint32_t dk_module_effects_count = sizeof dk_module_effects / sizeof dk_module_effects[0];

/* A slot's type knob runs 0 .. 127 / 6 (21.1667): one knob step is a type; the default sits in the middle of a step.
   The band knob runs 0 .. 127 / 32 (3.96875): 0 all, 1 low, 2 mid, 3 high. */
const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "fx1",
     .unit = "smash",
     .label = "Effect 1",
     .short_label = "FX1",
     .glyph = &dk_glyph_fx_smash_type,
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 127.0f / TYPE_STEPS,
     .dsp_def = (float)SOFT + 0.5f,
     .on_click = type_click}, /* a click lists the presets */
    {.size = sizeof(dk_parameter_def),
     .id = "amt1",
     .unit = "smash",
     .label = "Amount 1",
     .short_label = "AMT1",
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 1.0f,
     .dsp_def = 0.5f},
    {.size = sizeof(dk_parameter_def),
     .id = "fx2",
     .unit = "smash",
     .label = "Effect 2",
     .short_label = "FX2",
     .glyph = &dk_glyph_fx_smash_type,
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 127.0f / TYPE_STEPS,
     .dsp_def = (float)OFF + 0.5f},
    {.size = sizeof(dk_parameter_def),
     .id = "amt2",
     .unit = "smash",
     .label = "Amount 2",
     .short_label = "AMT2",
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 1.0f,
     .dsp_def = 0.5f},
    {.size = sizeof(dk_parameter_def),
     .id = "fx3",
     .unit = "smash",
     .label = "Effect 3",
     .short_label = "FX3",
     .glyph = &dk_glyph_fx_smash_type,
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 127.0f / TYPE_STEPS,
     .dsp_def = (float)OFF + 0.5f},
    {.size = sizeof(dk_parameter_def),
     .id = "amt3",
     .unit = "smash",
     .label = "Amount 3",
     .short_label = "AMT3",
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 1.0f,
     .dsp_def = 0.5f},
    {.size = sizeof(dk_parameter_def),
     .id = "band",
     .unit = "smash",
     .label = "Band",
     .short_label = "BAND",
     .glyph = &dk_glyph_fx_smash_band,
     .display = DK_PERCENT,
     .dsp_min = 0.0f,
     .dsp_max = 127.0f / BAND_STEPS,
     .dsp_def = 0.5f},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];