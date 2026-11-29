/* <dk/platform/dsp_link.h>: the per-block callback, the track words and the page words of the DSP link (needs core/dsp-link). Hand-written.

   `dk_dsp_link_open(ctx, &dl)` in `init`; without core/dsp-link it returns DK_E_MISSING. `dk_dsp_link_set_tick(dl, cb)` sets the one callback
   `void cb(const volatile u16 *rec)` (0: off) that runs every block in the block interrupt with the copy of the previous DSP reply record. It must
   be a short C function with no allocation and no logging. Clear it in `fini`: the runtime drops a callback that still points into the module after
   `fini`, but a module should not rely on that.

   `dk_dsp_link_track_word(dl, track, &w)` (runtime 0.13.3, any task, typically a page's draw callback) reads what the track's machine stored
   with DK_TRACK_WORD_STORE (sdk/dsp/contract/dk_track_word.inc) in the last reply record: DK_OK and `w` set (0: this track stored nothing),
   DK_E_RANGE for a track above 15, DK_E_NOT_FOUND when that record carries no track words (no machine stored in that block, or no record yet;
   `w` untouched). A value lives one block, so a page that must not blink keeps its last value for a few draws.

   `dk_dsp_link_page_word_set(dl, track, index, value)` (runtime 0.13.5, any task) sets page word `index` (0 to DK_PAGE_WORDS - 1) of `track` (0 to 15):
   a value of a machine's page that is no parameter, which the machine's render reads from `_dk_page_word` (sdk/dsp/contract/dk_page_word.inc; zero at
   the boot). The value is the module's own 32 bits. It reaches the DSP within a few blocks (one track a block, behind a running transfer such as a
   module load); it is not a modulation target and not p-lockable, and the runtime does not store it: the module keeps the values (its settings) and
   sets them again in `init`. The words belong to the track: set every word the machine reads. DK_OK, or DK_E_RANGE. */
#ifndef DK_DSP_LINK_H
#define DK_DSP_LINK_H
#include <dk/core/module.h>
#define DK_PAGE_WORDS 8 /* page words per track */
#endif
