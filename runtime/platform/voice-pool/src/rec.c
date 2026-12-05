/* core/voice-pool: live recording on a pool track (an audio track at VOICES above 1): a note recorded on a step that holds a trig
   is added to the trig's note list with its own velocity (a later pass overdubs a note under a chord instead of replacing it), and each note's
   length is set when its own key is let go. A step without a trig gets a new one from the stock recorder. Every other track records as stock.

   vp_rec_note stands in the recorder's call (cf.voice.hook.rec_note, the UI task), vp_rec_len the length call of the recorder's note-off
   (cf.voice.hook.rec_len, through vp_rec_len_shim in hooks.s, which adds the note). A trig holds NL_MAX notes; a note over that is dropped
   (as stock drops a fifth). */
#include <stdint.h>

#include "notes.h"
#include "pool.h"

extern uint8_t vp_nl_cut; /* guard.c */

#pragma GCC optimize("no-jump-tables", "no-tree-loop-distribute-patterns")

/* Anchors (module.toml [object.externs], ports/fw/voice.toml). */
extern void vp_stock_rec(void *project, uint32_t track, int32_t note, int32_t vel, int32_t fresh,
                         int32_t step, int32_t micro, int32_t a, int32_t b, int32_t c);
extern void *vp_rec_pattern(void *project);
extern void *vp_rec_track(void *pattern, uint32_t track);
extern int32_t vp_track_len(void *track);
extern int32_t vp_rec_step_map(void *track, int32_t step);
extern void vp_len_set_all(void *track, int32_t step, int32_t len);
extern uint32_t vp_stock_not_midi(void *obj, uint32_t track);
/* These return a byte in d0: the upper 24 bits are not theirs. */
extern uint32_t vp_trig_on(void *track, int32_t step);
extern uint32_t vp_rec_remap(void *track);
#define BYTE(x) ((x) & 0xffu)

#define SEQ_OBJ 0xf4 /* the recorder's argument of track_not_midi: project + 0xf4 */

/* A pool track: an audio track at VOICES DYN or above 1. */
static int listed(void *project, uint32_t track)
{
    return track < 16 && vp_poly(track) &&
           BYTE(vp_stock_not_midi((uint8_t *)project + SEQ_OBJ, track));
}

/* Is the note already in the list, or is there a place for it? */
static int room(const nl_elem *l, uint32_t n, int32_t note)
{
    if (!n || l[0].note == NL_NONE || note == l[0].note || n < NL_MAX)
        return 1;
    int32_t rel = note - l[0].note + NL_REL;
    for (uint32_t k = 1; k < n; k++)
        if (l[k].note == NL_NONE || l[k].note == (uint8_t)rel)
            return 1;
    return 0;
}

void vp_rec_note(void *project, uint32_t track, int32_t note, int32_t vel, int32_t fresh,
                 int32_t step, int32_t micro, int32_t a, int32_t b, int32_t c)
{
    if (!listed(project, track)) { /* stock: a trig of four (vp_nl_cut, guard.c) */
        vp_nl_cut = 1;
        vp_stock_rec(project, track, note, vel, fresh, step, micro, a, b, c);
        vp_nl_cut = 0;
        return;
    }
    void *tr = vp_rec_track(vp_rec_pattern(project), track);
    int32_t s = step < 0 ? 0 : step > 127 ? 127 : step;
    if (BYTE(vp_rec_remap(tr)))
        s = vp_rec_step_map(tr, s);
    if (s < 0 || s >= vp_track_len(tr) || !BYTE(vp_trig_on(tr, s))) { /* a new trig */
        vp_stock_rec(project, track, note, vel, fresh, step, micro, a, b, c);
        return;
    }
    static nl_elem l[NL_READ]; /* UI task only; the task's stack is small */
    uint32_t n = nl_read(tr, s, l, NL_READ);
    if (!room(l, n, note)) { /* the trig holds NL_MAX notes: dropped */
        vp_nl_stats[1]++;
        return;
    }
    /* The stock recorder keeps its record of the note (the note-off finds the step by it); then the list as it was plus the note. */
    vp_stock_rec(project, track, note, vel, 0, step, micro, a, b, c);
    nl_add(tr, s, l, n, note, vel);
}

/* The length of a note let go in live recording: on a pool track that note's own. */
void vp_rec_len(void *track, int32_t step, int32_t len, int32_t note, void *project)
{
    if (listed(project, nl_track(track)) && step >= 0 && step < vp_track_len(track)) {
        nl_elem e;
        /* the note's own entry; a note that has none (dropped: the trig or the pool was full) changes no other note's length */
        if (nl_set_len(track, step, note, len) || nl_read(track, step, &e, 1))
            return;
    }
    vp_len_set_all(track, step, len);
}
