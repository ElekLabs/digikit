/* test/glyph-set: every knob-size glyph of the default set with more than one frame (all value and states glyphs), one per parameter: 5 machines g0 to g4 of 6 parameters
   and two effects f0 (7 parameters) and f1 (5 with a glyph and one without). A value glyph is on a range of 0 to 127 (a machine) or on the unit range of the effect, a bipolar one on -64 to 63 (an effect), a states glyph on 0 to
   its state count minus one. The DSP routines do nothing. The fixture of services/machines/tests/device/glyph-set.device.test.ts. */
#include <dk/core/module.h>
#include <dk/page/gen/page_consts.h>
#include <dk_glyphs.h>
#include "module_ids.h"

static int32_t init(dk_module_ctx *ctx)
{
    dk_machine *m;
    dk_page *p;
    dk_param *q;

    m = dk_machine_add(ctx, DK_MACHINE_ID_G0, "Glyphs 0", "GL0");
    p = dk_machine_add_page(m, "Glyphs 0", "GL0");
    q = dk_machine_page_add_param(p, "lfo/trig-mode", "TRIGM", 0);
    dk_machine_param_set_range(q, 0, 4);
    dk_machine_param_set_glyph(q, &dk_glyph_lfo_trig_mode);
    q = dk_machine_page_add_param(p, "env/curve", "CURVE", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_env_curve);
    q = dk_machine_page_add_param(p, "pitch/bend-amount", "BENDA", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_pitch_bend_amount);
    q = dk_machine_page_add_param(p, "play/mode", "MODE", 0);
    dk_machine_param_set_range(q, 0, 3);
    dk_machine_param_set_glyph(q, &dk_glyph_play_mode);
    q = dk_machine_page_add_param(p, "mod/depth", "DEPTH", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_mod_depth);
    q = dk_machine_page_add_param(p, "pitch/detune", "DETUN", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_pitch_detune);

    m = dk_machine_add(ctx, DK_MACHINE_ID_G1, "Glyphs 1", "GL1");
    p = dk_machine_add_page(m, "Glyphs 1", "GL1");
    q = dk_machine_page_add_param(p, "wave/saw-square", "SAWSQ", 0);
    dk_machine_param_set_range(q, 0, 1);
    dk_machine_param_set_glyph(q, &dk_glyph_wave_saw_square);
    q = dk_machine_page_add_param(p, "pitch/bend", "BEND", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_pitch_bend);
    q = dk_machine_page_add_param(p, "play/end-knob", "ENDKN", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_play_end_knob);
    q = dk_machine_page_add_param(p, "widget/switch", "SWITC", 0);
    dk_machine_param_set_range(q, 0, 1);
    dk_machine_param_set_glyph(q, &dk_glyph_widget_switch);
    q = dk_machine_page_add_param(p, "widget/knob-bipolar", "KNOBB", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_widget_knob_bipolar);
    q = dk_machine_page_add_param(p, "play/start-knob", "START", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_play_start_knob);

    m = dk_machine_add(ctx, DK_MACHINE_ID_G2, "Glyphs 2", "GL2");
    p = dk_machine_add_page(m, "Glyphs 2", "GL2");
    q = dk_machine_page_add_param(p, "widget/pan", "PAN", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_widget_pan);
    q = dk_machine_page_add_param(p, "tone/bright", "BRIGH", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_tone_bright);
    q = dk_machine_page_add_param(p, "widget/tune", "TUNE", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_widget_tune);
    q = dk_machine_page_add_param(p, "tone/drive", "DRIVE", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_tone_drive);
    q = dk_machine_page_add_param(p, "tone/fm", "FM", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_tone_fm);
    q = dk_machine_page_add_param(p, "tone/fold", "FOLD", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_tone_fold);

    m = dk_machine_add(ctx, DK_MACHINE_ID_G3, "Glyphs 3", "GL3");
    p = dk_machine_add_page(m, "Glyphs 3", "GL3");
    q = dk_machine_page_add_param(p, "tone/pd-curve", "PDCUR", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_tone_pd_curve);
    q = dk_machine_page_add_param(p, "tone/pd", "PD", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_tone_pd);
    q = dk_machine_page_add_param(p, "tone/ratio", "RATIO", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_tone_ratio);
    q = dk_machine_page_add_param(p, "tone/softness", "SOFTN", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_tone_softness);
    q = dk_machine_page_add_param(p, "tone/sub-fold", "SUBFO", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_tone_sub_fold);
    q = dk_machine_page_add_param(p, "voice/pick", "PICK", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_voice_pick);

    m = dk_machine_add(ctx, DK_MACHINE_ID_G4, "Glyphs 4", "GL4");
    p = dk_machine_add_page(m, "Glyphs 4", "GL4");
    q = dk_machine_page_add_param(p, "wave/pulse", "PULSE", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_wave_pulse);
    q = dk_machine_page_add_param(p, "wave/saw-pulse", "SAWPU", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_wave_saw_pulse);
    q = dk_machine_page_add_param(p, "widget/bar", "BAR", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_widget_bar);
    q = dk_machine_page_add_param(p, "widget/fader", "FADER", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_widget_fader);
    q = dk_machine_page_add_param(p, "widget/knob", "KNOB", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_widget_knob);
    q = dk_machine_page_add_param(p, "widget/steps", "STEPS", 64);
    dk_machine_param_set_glyph(q, &dk_glyph_widget_steps);

    dk_fx *fx;

    fx = dk_fx_add(ctx, DK_FX_ID_F0, "Glyph FX 0", "GF0");
    dk_fx_set_routes(fx, DK_ROUTE_MASTER, DK_ROUTE_MASTER);
    p = dk_fx_add_page(fx, "Glyph FX 0", "GF0");
    q = dk_fx_page_add_param(p, "fx/freqshift", "FREQS", DK_BIPOLAR, -64.0f, 63.0f, 0.0f);
    dk_fx_param_set_glyph(q, &dk_glyph_fx_freqshift);
    q = dk_fx_page_add_param(p, "fx/sweep-dir", "SWEEP", DK_BIPOLAR, -64.0f, 63.0f, 0.0f);
    dk_fx_param_set_glyph(q, &dk_glyph_fx_sweep_dir);
    q = dk_fx_page_add_param(p, "fx/feedback", "FEEDB", DK_PERCENT, 0.0f, 1.0f, 0.0f);
    dk_fx_param_set_glyph(q, &dk_glyph_fx_feedback);
    q = dk_fx_page_add_param(p, "fx/mix", "MIX", DK_PERCENT, 0.0f, 1.0f, 0.0f);
    dk_fx_param_set_glyph(q, &dk_glyph_fx_mix);
    q = dk_fx_page_add_param(p, "fx/notch-density", "NOTCH", DK_PERCENT, 0.0f, 1.0f, 0.0f);
    dk_fx_param_set_glyph(q, &dk_glyph_fx_notch_density);
    q = dk_fx_page_add_param(p, "fx/rate", "RATE", DK_PERCENT, 0.0f, 1.0f, 0.0f);
    dk_fx_param_set_glyph(q, &dk_glyph_fx_rate);
    q = dk_fx_page_add_param(p, "fx/spread", "SPREA", DK_PERCENT, 0.0f, 1.0f, 0.0f);
    dk_fx_param_set_glyph(q, &dk_glyph_fx_spread);

    fx = dk_fx_add(ctx, DK_FX_ID_F1, "Glyph FX 1", "GF1");
    dk_fx_set_routes(fx, DK_ROUTE_MASTER, DK_ROUTE_MASTER);
    p = dk_fx_add_page(fx, "Glyph FX 1", "GF1");
    q = dk_fx_page_add_param(p, "filter/cutoff", "CUTOF", DK_PERCENT, 0.0f, 1.0f, 0.0f);
    dk_fx_param_set_glyph(q, &dk_glyph_filter_cutoff);
    q = dk_fx_page_add_param(p, "filter/notch-depth", "NOTCH", DK_PERCENT, 0.0f, 1.0f, 0.0f);
    dk_fx_param_set_glyph(q, &dk_glyph_filter_notch_depth);
    q = dk_fx_page_add_param(p, "filter/resonance", "RESON", DK_PERCENT, 0.0f, 1.0f, 0.0f);
    dk_fx_param_set_glyph(q, &dk_glyph_filter_resonance);
    q = dk_fx_page_add_param(p, "env/decay", "DECAY", DK_PERCENT, 0.0f, 1.0f, 0.0f);
    dk_fx_param_set_glyph(q, &dk_glyph_env_decay);
    q = dk_fx_page_add_param(p, "wave/morph", "MORPH", DK_PERCENT, 0.0f, 1.0f, 0.0f);
    dk_fx_param_set_glyph(q, &dk_glyph_wave_morph);
    /* no glyph: the stock knob keeps its cell, after the glyph of wave/morph (the device test checks it follows its value). A machine page has no room for it: a DT2 page holds 6 parameters */
    dk_fx_page_add_param(p, "Plain", "PLAIN", DK_PERCENT, 0.0f, 1.0f, 0.0f);
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
