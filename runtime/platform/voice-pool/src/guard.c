/* core/voice-pool: the stock edits that would cut a note list (notes.h) back to four entries.

   - The NOTn setter (TRIG page NOTE, the recorder's NOT1..NOT4 writes, a MIDI track's NOT2..NOT4) reads the step's list, resizes it to four and
     writes it back: vp_not_resize stands in the resize (cf.voice.hook.not_resize) and only pads a shorter list, so notes 5..16 stay.
   - A trig reset (a cleared or new trig, the steps a held note passes in live recording, FREEZE) sets NOT2..NOT4 to none: there the list is cut to
     four first (cf.voice.hook.reset_notes, voice_pool_reset_hook in hooks.s), so a cleared trig leaves no notes behind.
   - The stock recorder on a track that is not a pool track keeps a trig of four (vp_nl_cut, set by rec.c around its call). */
#include <stdint.h>

#include "notes.h"
#include "pool.h"

#pragma GCC optimize("no-jump-tables", "no-tree-loop-distribute-patterns")

extern void vp_vec_resize(void *vec, uint32_t n, const void *fill);

uint8_t vp_nl_cut;   /* the stock resize cuts (stock behaviour) while set */
uint32_t vp_nl_kept; /* resizes that kept a longer list (read by the device test) */

/* Called by vp_not_resize_shim (hooks.s) with the setter's track object (a2 at both sites): a list longer than four is kept on every track (only
   the note-list writers make one; a stock list is four entries, where this is the stock no-op). */
void vp_not_resize(void *vec, uint32_t n, const void *fill, void *track)
{
    const uint8_t *const *v = (const uint8_t *const *)vec; /* {begin, end, cap} */
    uint32_t t = track ? nl_track(track) : 16;
    if (!vp_nl_cut && t < 16 && (uint32_t)(v[1] - v[0]) >= 4 * n) {
        if ((uint32_t)(v[1] - v[0]) > 4 * n)
            vp_nl_kept++;
        return;
    }
    vp_vec_resize(vec, n, fill);
}

void vp_reset_notes(void *track, int32_t step)
{
    nl_elem l[NL_STOCK + 1];
    if (nl_read(track, step, l, NL_STOCK + 1) > NL_STOCK)
        nl_write(track, step, l, NL_STOCK);
}

extern void vp_vel_set_all(void *track, int32_t step, int32_t vel);
extern void vp_len_set_all(void *track, int32_t step, int32_t len);

/* A trig's velocity (byte 1) or length (byte 2) set to a value (TrigParameterSet::vfunc_17, cf.voice.hook.trig_vel_set / trig_len_set). The stock
   setter writes every note; when the notes differ (a note with its own value), only entry 0 and the notes that follow it (the same value as entry 0,
   or 0xff: the track's) take the new value. */
static int set_own(void *track, int32_t step, int32_t value, uint32_t field)
{
    static nl_elem l[NL_READ]; /* UI task only */
    uint32_t n = nl_read(track, step, l, NL_READ), k, same = 1;
    uint8_t *f0 = &l[0].note + field;
    for (k = 1; k < n; k++)
        if ((&l[k].note)[field] != *f0)
            same = 0;
    if (n < 2 || same)
        return 0;
    uint8_t old = *f0;
    for (k = 0; k < n; k++) {
        uint8_t *f = &l[k].note + field;
        if (k == 0 || *f == old || *f == NL_NONE)
            *f = (uint8_t)value;
    }
    return nl_write(track, step, l, n) == 0;
}

void vp_trig_vel_set(void *track, int32_t step, int32_t value)
{
    if (!set_own(track, step, value, 1))
        vp_vel_set_all(track, step, value);
}

void vp_trig_len_set(void *track, int32_t step, int32_t value)
{
    if (!set_own(track, step, value, 2))
        vp_len_set_all(track, step, value);
}
