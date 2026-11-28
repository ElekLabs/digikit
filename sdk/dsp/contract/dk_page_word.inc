// dk_page_word.inc: the page words, values of a machine's page for its DSP code (docs/plans/machine-page-words.md). Hand-written.
//
// `_dk_page_word` (core/dsp-link, exported by core/dyndsp) holds 8 words for each of the 16 tracks: word i of track t is at byte
// `_dk_page_word + 32 t + 4 i`. The ColdFire sets them with dk_dsp_link_page_word_set (<dk/gen/imports.h>); they are 0 at the boot. A word
// is the module's own 32-bit value (no unit, no clamp); one aligned store, so a render reads the old or the new value. The track is word
// DK_IN_W_TRACK of dk_voice_in. Include this file once per module.
#ifndef DK_PAGE_WORD_INC
#define DK_PAGE_WORD_INC
.EXTERN _dk_page_word;
#define DK_PAGE_WORDS 8
#endif
