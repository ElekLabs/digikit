/* The machine of alexdorfler/tekk — a kick drum synth ported from TSS Kickforge. Six parameters
   (the Digitakt II knob limit): DECAY, TONE, DRIVE, SUB, PUNCH, LEVEL. The DSP symbols are
   _tekk_render, _tekk_note_on and _tekk_desc of src/dsp/tekk.s; the adapter passes the parameter
   words in this order via R12 (word 0 = DECAY ... word 5 = LEVEL, each 0 .. 0x7f00 = UI 0 .. 127). */
#include <dk/core/module.h>
#include <dk_glyphs.h>
#include "module_ids.h"

static int32_t init(dk_module_ctx *ctx)
{
    dk_machine *m = dk_machine_add(ctx, DK_MACHINE_ID_TEKK, "Tekk", "TEKK");
    dk_page *p = dk_machine_add_page(m, "Tekk", "TEKK");

    dk_param *decay = dk_machine_page_add_param(p, "Decay", "DECAY", 64);
    dk_machine_param_set_glyph(decay, &dk_glyph_env_decay);

    dk_param *tone = dk_machine_page_add_param(p, "Tone", "TONE", 80);
    dk_machine_param_set_glyph(tone, &dk_glyph_tone_bright);

    dk_param *drive = dk_machine_page_add_param(p, "Drive", "DRIVE", 40);

    dk_param *sub = dk_machine_page_add_param(p, "Sub", "SUB", 50);
    dk_machine_param_set_glyph(sub, &dk_glyph_tone_softness);

    dk_param *punch = dk_machine_page_add_param(p, "Punch", "PUNCH", 60);
    dk_machine_param_set_glyph(punch, &dk_glyph_voice_pick);

    dk_param *level = dk_machine_page_add_param(p, "Level", "LEVEL", 100);

    (void)drive;
    (void)level;

    return DK_OK;
}

const dk_module_def dk_module = {.init = init};