/* core/voice-pool: the stock edits that would cut a note list (notes.h) back to four entries.

   - The NOTn setter (TRIG page NOTE, the recorder's NOT1..NOT4 writes, a MIDI track's NOT2..NOT4) reads the step's list, resizes it to four and
     writes it back: vp_not_resize stands in the resize (cf.voice.hook.not_resize) and only pads a shorter list, so notes 5..16 stay.
   - A trig reset (a cleared or new trig, the steps a held note passes in live recording, FREEZE) sets NOT2..NOT4 to none: there the list is cut to
     four first (cf.voice.hook.reset_notes, voice_pool_reset_hook in hooks.s), so a cleared trig leaves no notes behind.
   - The stock recorder on a track that is not a pool track keeps a trig of four (vp_nl_cut, set by rec.c around its call). */
#include <stdint.h>

#include "notes.h"

#pragma GCC optimize("no-jump-tables", "no-tree-loop-distribute-patterns")

extern void vp_vec_resize(void *vec, uint32_t n, const void *fill);

uint8_t vp_nl_cut;   /* the stock resize cuts (stock behaviour) while set */
uint32_t vp_nl_kept; /* resizes that kept a longer list (read by the device test) */

void vp_not_resize(void *vec, uint32_t n, const void *fill)
{
    const uint8_t *const *v = (const uint8_t *const *)vec; /* {begin, end, cap} */
    if (!vp_nl_cut && (uint32_t)(v[1] - v[0]) >= 4 * n) {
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
