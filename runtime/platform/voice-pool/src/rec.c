/* core/voice-pool: live recording of a held chord of more than four notes on a pool track (docs/plans/voice-pool.md section 4b). A trig stores
   NOT1..NOT4; the stock recorder drops a fifth note of the step. vp_rec_note stands in the recorder's call (cf.voice.hook.rec_note, the UI task):
   a note for a step whose trig already holds four goes to the next step, micro timed to 1/24 step after the chord (notes 5 to 8), then
   to the step before, 1/24 step before the chord (notes 9 to 12). A neighbouring step that holds a trig of its own is left alone;
   without a place the note goes to the stock recorder as before. */
#include <stdint.h>

#include "pool.h"

#pragma GCC optimize("no-jump-tables", "no-tree-loop-distribute-patterns")

/* Anchors (module.toml [object.externs], ports/fw/voice.toml). */
extern void vp_stock_rec(void *project, uint32_t track, int32_t note, int32_t vel, int32_t fresh,
                         int32_t step, int32_t micro, int32_t a, int32_t b, int32_t c);
extern void *vp_rec_pattern(void *project);
extern void *vp_rec_track(void *pattern, uint32_t track);
extern void vp_trig_micro_set(void *track, int32_t step, int32_t value);
extern int32_t vp_track_len(void *track);
/* These four return a byte in d0: the upper 24 bits are not theirs. */
extern uint32_t vp_trig_on(void *track, int32_t step);
extern uint32_t vp_trig_note4(void *track, int32_t step);
extern uint32_t vp_rec_quantize(void *obj);
extern uint32_t vp_rec_remap(void *track);
#define BYTE(x) ((x) & 0xffu)

#define MICRO_STEP 24 /* micro timing units per step */
#define MICRO_MAX 23
#define QUANT_OBJ 0x30 /* the recorder's argument of rec_quantize: project + 0x30 */

/* The neighbour trigs this chord made: per track the chord's step and, for the next step [0] and the step before [1], the step + 1 (0 none). */
static struct {
    int16_t at;
    uint8_t made[2];
} g_over[16];

/* 0 when the recorder itself stores the note; else the note went to a neighbour step. */
static int overflow(void *project, uint32_t track, int32_t note, int32_t vel, int32_t step,
                    int32_t micro, int32_t a, int32_t b, int32_t c)
{
    void *tr = vp_rec_track(vp_rec_pattern(project), track);
    int32_t len = vp_track_len(tr);
    if (BYTE(vp_rec_remap(tr))) /* the recorder maps the step itself: left to it */
        return 0;
    if (step < 0 || step >= len || len < 3 || !BYTE(vp_trig_on(tr, step)) ||
        BYTE(vp_trig_note4(tr, step)) == 0xff)
        return 0;
    if (g_over[track].at != step) {
        g_over[track].at = (int16_t)step;
        g_over[track].made[0] = g_over[track].made[1] = 0;
    }
    if (BYTE(vp_rec_quantize((uint8_t *)project + QUANT_OBJ)))
        micro = 0;
    /* The next step first, 1/24 step after the chord; a chord played before its step's grid line (micro below 0) has room on the step
       before instead (1/24 step before the chord), so that one first. The other side is clamped to the largest micro timing. */
    for (int32_t i = 0; i < 2; i++) {
        int32_t d = micro < 0 ? !i : i;
        int32_t to = (step + (d ? len - 1 : 1)) % len; /* the pattern goes round */
        uint32_t on = BYTE(vp_trig_on(tr, to));
        int mine = on && g_over[track].made[d] == to + 1;
        if (mine ? BYTE(vp_trig_note4(tr, to)) != 0xff : on)
            continue; /* full, or a trig of its own: not overwritten */
        /* the note's own time seen from that step, one unit off the chord: two trigs of a track on one tick play as one (measured:
           the chord's own four notes were lost) */
        int32_t m = micro + (d ? MICRO_STEP - 1 : 1 - MICRO_STEP);
        m = m < -MICRO_MAX ? -MICRO_MAX : m > MICRO_MAX ? MICRO_MAX : m;
        /* a new trig there, or its next note; the recorder stores no micro timing when quantised or for an added note */
        vp_stock_rec(project, track, note, vel, 0, to, m, a, b, c);
        vp_trig_micro_set(tr, to, 0x40 + m);
        g_over[track].made[d] = (uint8_t)(to + 1);
        return 1;
    }
    return 0;
}

void vp_rec_note(void *project, uint32_t track, int32_t note, int32_t vel, int32_t fresh,
                 int32_t step, int32_t micro, int32_t a, int32_t b, int32_t c)
{
    if (track < 16) {
        if (fresh)
            g_over[track].at = -1; /* a new chord */
        else if (vp_voices[track] > 1 && overflow(project, track, note, vel, step, micro, a, b, c))
            return;
    }
    vp_stock_rec(project, track, note, vel, fresh, step, micro, a, b, c);
}
